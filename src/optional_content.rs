//! Optional content groups and the default configuration (§8.11).
//!
//! The catalog's `/OCProperties` declares the groups a document may show or
//! hide and the `/D` configuration a reader starts from. This module reads
//! that dictionary into [`OptionalContent`] with each group's name, intent and
//! default visibility; rendering honours the same default configuration.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most entries any `/OCProperties` array may carry.
pub(crate) const MAX_OC_ENTRIES: usize = 4096;
/// Most `/ON` and `/OFF` entries across every configuration together.
pub(crate) const MAX_OC_CONFIG_ENTRIES: usize = MAX_OC_ENTRIES * 16;
/// How many indirect references may be followed while resolving one value.
const MAX_OC_DEPTH: usize = 32;
/// Most bytes one group name or intent name may hold.
pub(crate) const MAX_OC_STRING_BYTES: usize = 4096;

/// The `/BaseState` entry of an optional content configuration (§8.11.4.3).
///
/// When absent the standard's default is [`On`](Self::On).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OptionalContentBaseState {
    /// `/ON`: groups not listed in `/OFF` are visible.
    #[default]
    On,
    /// `/OFF`: groups not listed in `/ON` are hidden.
    Off,
    /// `/Unchanged`: groups keep their previous state; a freshly opened
    /// document treats an unlisted group as visible.
    Unchanged,
}

/// One optional content group (an OCG, `/Type /OCG`) (§8.11.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentGroup {
    /// The group's indirect object id.
    pub id: ObjectId,
    /// `/Name`, the group's display name, when the dictionary states one.
    pub name: Option<String>,
    /// `/Intent`, one or more names such as `View` or `Design`; defaults to
    /// `View` when the dictionary omits it (§8.11.2.3).
    pub intent: Vec<String>,
    /// Whether the document's default configuration shows this group.
    pub visible_by_default: bool,
}

/// A default optional content configuration to author (§8.11.4.3).
///
/// The group ids name entries of [`OptionalContent::groups`]; every id must
/// match a declared group, may appear at most once in `on` and `off`, and
/// may not appear in both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentDefault {
    /// `/BaseState` of the default configuration.
    pub base_state: OptionalContentBaseState,
    /// Group object ids listed in `/D /ON`.
    pub on: Vec<ObjectId>,
    /// Group object ids listed in `/D /OFF`.
    pub off: Vec<ObjectId>,
}

/// The catalog's optional content properties (§8.11.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContent {
    /// Every group declared in `/OCGs`, in declaration order.
    pub groups: Vec<OptionalContentGroup>,
    /// `/BaseState` of the configuration the reader starts from.
    pub base_state: OptionalContentBaseState,
    /// The groups the selected configuration lists in `/ON`.
    pub on: Vec<ObjectId>,
    /// The groups the selected configuration lists in `/OFF`.
    pub off: Vec<ObjectId>,
}

impl OptionalContent {
    /// Whether the default configuration shows `id`.
    ///
    /// Unknown references — including a group the document never declared —
    /// are visible, so a dangling `/OC` does not silently hide content.
    pub fn is_visible(&self, id: ObjectId) -> bool {
        self.groups
            .iter()
            .find(|group| group.id.number == id.number)
            .is_none_or(|group| group.visible_by_default)
    }
}

impl Document {
    /// Read the catalog's `/OCProperties` optional content declaration (§8.11).
    ///
    /// Returns `None` when the catalog carries no `/OCProperties` (or its
    /// value is null). The default configuration is `/D`, or the `/Configs`
    /// entry `/D`'s `/AS` names when present. Each returned group carries its
    /// default visibility; `/ON` wins if a configuration lists a group in both
    /// `/ON` and `/OFF`.
    ///
    /// Malformed dictionaries, arrays and entries are refused, reference
    /// chains are followed with cycle and depth bounds, and `/OCGs`, `/ON`,
    /// `/OFF`, `/Configs` and `/Intent` lists are capped at 4096 entries.
    pub fn optional_content(&self) -> Result<Option<OptionalContent>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        let Some(value) = self.with_object(root, |object| {
            let Object::Dictionary(catalog) = object else {
                return Err(Error::Malformed {
                    what: "catalog /Root is not a dictionary",
                    offset: None,
                });
            };
            Ok(catalog.get(b"OCProperties").cloned())
        })?
        else {
            return Ok(None);
        };
        let properties = self.resolve_oc(&value)?;
        let Object::Dictionary(properties) = properties else {
            if matches!(properties, Object::Null) {
                return Ok(None);
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };

        let mut groups = self.oc_groups(&properties)?;
        let Some(config) = self.oc_config(&properties)? else {
            return Ok(Some(OptionalContent {
                groups,
                base_state: OptionalContentBaseState::On,
                on: Vec::new(),
                off: Vec::new(),
            }));
        };

        let base_state = match config.get(b"BaseState") {
            Some(value) => match self.resolve_oc(value)? {
                Object::Name(name) => match name.as_slice() {
                    b"ON" => OptionalContentBaseState::On,
                    b"OFF" => OptionalContentBaseState::Off,
                    b"Unchanged" => OptionalContentBaseState::Unchanged,
                    _ => {
                        return Err(Error::malformed(
                            "optional content /BaseState must be ON, OFF or Unchanged",
                        ));
                    }
                },
                _ => {
                    return Err(Error::malformed(
                        "optional content /BaseState must be a name",
                    ));
                }
            },
            None => OptionalContentBaseState::On,
        };
        let mut budget = MAX_OC_CONFIG_ENTRIES;
        let on = self.oc_config_entries(&config, b"ON", &mut budget)?;
        let off = self.oc_config_entries(&config, b"OFF", &mut budget)?;

        let base_visible = !matches!(base_state, OptionalContentBaseState::Off);
        for group in &mut groups {
            let mut visible = base_visible;
            if off.iter().any(|id| id.number == group.id.number) {
                visible = false;
            }
            if on.iter().any(|id| id.number == group.id.number) {
                visible = true;
            }
            if self.usage_view_hides(group.id) {
                visible = false;
            }
            group.visible_by_default = visible;
        }
        Ok(Some(OptionalContent {
            groups,
            base_state,
            on,
            off,
        }))
    }

    /// The groups declared in the catalog's `/OCProperties` (§8.11.2).
    ///
    /// A convenience over [`Document::optional_content`] returning an empty
    /// list when the document declares none.
    pub fn optional_content_groups(&self) -> Result<Vec<OptionalContentGroup>> {
        Ok(self
            .optional_content()?
            .map(|content| content.groups)
            .unwrap_or_default())
    }

    /// Follow indirect references to the object they name, refusing cycles
    /// and chains deeper than [`MAX_OC_DEPTH`].
    pub(crate) fn resolve_oc(&self, object: &Object) -> Result<Object> {
        let mut current = object.clone();
        let mut path: Vec<u32> = Vec::new();
        loop {
            let Object::Reference(id) = current else {
                return Ok(current);
            };
            if path.contains(&id.number) {
                return Err(Error::malformed("optional content reference cycle"));
            }
            if path.len() >= MAX_OC_DEPTH {
                return Err(Error::malformed(
                    "optional content reference chain is too deep",
                ));
            }
            path.push(id.number);
            current = self.get_object(id)?;
        }
    }

    /// Whether a group dictionary states `/Usage /View /ViewState /OFF`
    /// (`8.11.4.4`), which hides it for viewing applications.
    fn usage_view_hides(&self, id: ObjectId) -> bool {
        let Ok(Object::Dictionary(dict)) = self.get_object(id) else {
            return false;
        };
        crate::oc_usage::hides_view(self, &dict)
    }

    /// Parse `/OCGs` into groups; visibility is filled in after the
    /// configuration is read.
    fn oc_groups(&self, properties: &Dictionary) -> Result<Vec<OptionalContentGroup>> {
        let Some(entries) = properties.get(b"OCGs") else {
            return Err(Error::malformed("/OCProperties /OCGs must be an array"));
        };
        let entries = self.resolve_oc(entries)?;
        let Object::Array(entries) = entries else {
            return Err(Error::malformed("/OCProperties /OCGs must be an array"));
        };
        if entries.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "/OCProperties /OCGs entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        let mut groups: Vec<OptionalContentGroup> = Vec::with_capacity(entries.len());
        for entry in &entries {
            let Object::Reference(id) = entry else {
                return Err(Error::malformed(
                    "/OCProperties /OCGs entry must be an indirect reference",
                ));
            };
            if groups.iter().any(|group| group.id.number == id.number) {
                continue;
            }
            let Object::Dictionary(dict) = self.resolve_oc(entry)? else {
                return Err(Error::malformed(
                    "an optional content group must be a dictionary",
                ));
            };
            let name = match dict.get(b"Name") {
                Some(value) => match self.resolve_oc(value)? {
                    Object::String(string) => {
                        if string.as_bytes().len() > MAX_OC_STRING_BYTES * 2 + 2 {
                            return Err(Error::TooMany {
                                what: "an optional content group name",
                                limit: MAX_OC_STRING_BYTES,
                            });
                        }
                        let text = string.text_value();
                        if text.len() > MAX_OC_STRING_BYTES {
                            return Err(Error::TooMany {
                                what: "an optional content group name",
                                limit: MAX_OC_STRING_BYTES,
                            });
                        }
                        Some(text)
                    }
                    _ => {
                        return Err(Error::malformed(
                            "an optional content group /Name must be a string",
                        ));
                    }
                },
                None => None,
            };
            let intent = match dict.get(b"Intent") {
                Some(value) => match self.resolve_oc(value)? {
                    Object::Name(name) => vec![oc_name(&name)?],
                    Object::Array(items) => {
                        if items.len() > MAX_OC_ENTRIES {
                            return Err(Error::TooMany {
                                what: "optional content group /Intent entries",
                                limit: MAX_OC_ENTRIES,
                            });
                        }
                        let mut intents = Vec::with_capacity(items.len());
                        for item in &items {
                            match self.resolve_oc(item)? {
                                Object::Name(name) => intents.push(oc_name(&name)?),
                                _ => {
                                    return Err(Error::malformed(
                                        "an optional content group /Intent entry must be a name",
                                    ));
                                }
                            }
                        }
                        intents
                    }
                    _ => {
                        return Err(Error::malformed(
                            "an optional content group /Intent must be a name or an array of names",
                        ));
                    }
                },
                None => vec![String::from("View")],
            };
            groups.push(OptionalContentGroup {
                id: *id,
                name,
                intent,
                visible_by_default: true,
            });
        }
        Ok(groups)
    }

    /// The configuration a reader starts from: `/D`, or the `/Configs` entry
    /// named by `/D`'s `/AS` when one matches.
    pub(crate) fn oc_config(&self, properties: &Dictionary) -> Result<Option<Dictionary>> {
        let default = match properties.get(b"D") {
            Some(value) => match self.resolve_oc(value)? {
                Object::Dictionary(dict) => Some(dict),
                Object::Null => None,
                _ => return Err(Error::malformed("/OCProperties /D must be a dictionary")),
            },
            None => None,
        };
        let Some(default) = default else {
            return Ok(None);
        };
        let Some(as_value) = default.get(b"AS") else {
            return Ok(Some(default));
        };
        let Object::Name(as_name) = self.resolve_oc(as_value)? else {
            return Err(Error::malformed("/OCProperties /D /AS must be a name"));
        };
        // `/Configs` is a sibling of `/D` in `/OCProperties` (Table 99), not
        // an entry of the configuration dictionary itself.
        let Some(configs) = properties.get(b"Configs") else {
            return Ok(Some(default));
        };
        let Object::Array(configs) = self.resolve_oc(configs)? else {
            return Err(Error::malformed("/OCProperties /Configs must be an array"));
        };
        if configs.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "/OCProperties /Configs entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        for config in &configs {
            let Object::Dictionary(dict) = self.resolve_oc(config)? else {
                return Err(Error::malformed(
                    "an optional content configuration must be a dictionary",
                ));
            };
            let Some(name_value) = dict.get(b"Name") else {
                continue;
            };
            let matches = match self.resolve_oc(name_value)? {
                Object::String(name) => name.text_value().as_bytes() == as_name.as_slice(),
                Object::Name(name) => name == as_name,
                _ => {
                    return Err(Error::malformed(
                        "an optional content configuration /Name must be a string",
                    ));
                }
            };
            if matches {
                return Ok(Some(dict));
            }
        }
        Ok(Some(default))
    }

    /// Parse one `/ON` or `/OFF` array of group references.
    pub(crate) fn oc_config_entries(
        &self,
        config: &Dictionary,
        key: &[u8],
        budget: &mut usize,
    ) -> Result<Vec<ObjectId>> {
        let Some(value) = config.get(key) else {
            return Ok(Vec::new());
        };
        let Object::Array(entries) = self.resolve_oc(value)? else {
            return Err(Error::malformed(
                "an optional content configuration /ON and /OFF must be arrays",
            ));
        };
        if entries.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "optional content configuration entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        if entries.len() > *budget {
            return Err(Error::TooMany {
                what: "optional content configuration entries",
                limit: MAX_OC_CONFIG_ENTRIES,
            });
        }
        *budget -= entries.len();
        let mut ids = Vec::with_capacity(entries.len());
        for entry in &entries {
            let Object::Reference(id) = entry else {
                return Err(Error::malformed(
                    "an optional content /ON or /OFF entry must be an indirect reference",
                ));
            };
            if !matches!(self.resolve_oc(entry)?, Object::Dictionary(_)) {
                return Err(Error::malformed(
                    "an optional content /ON or /OFF entry must name a dictionary",
                ));
            }
            ids.push(*id);
        }
        Ok(ids)
    }
}

/// A PDF name as a bounded `String`.
pub(crate) fn oc_name(bytes: &[u8]) -> Result<String> {
    if bytes.len() > MAX_OC_STRING_BYTES {
        return Err(Error::TooMany {
            what: "an optional content name",
            limit: MAX_OC_STRING_BYTES,
        });
    }
    Ok(String::from_utf8_lossy(bytes).into_owned())
}
