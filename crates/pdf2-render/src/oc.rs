//! Optional-content gating for the content walker (§8.11).
//!
//! Visibility comes from the document's default configuration through
//! [`pdf2::Document::optional_content`]. Marked-content property lists (inline
//! or named in `/Resources /Properties`), `/OC` on Form and image XObjects,
//! direct OCG dictionaries and optional content membership dictionaries
//! (`/OCMD`) are all reduced to a single boolean. Missing references and
//! malformed declarations never hide content.

use std::collections::BTreeMap;

use pdf2::{Dictionary, Document, Object, ObjectId, OptionalContentBaseState};

/// Most indirect references followed while resolving one optional-content
/// value.
const MAX_OC_DEPTH: usize = 32;
/// How deep a `/Properties` name lookup may recurse.
const MAX_PROPERTY_DEPTH: usize = 16;

/// The document's default optional-content visibility (8.11.4).
#[derive(Debug, Clone)]
pub(crate) struct OcState {
    /// Visibility of every declared OCG, by object number.
    groups: BTreeMap<u32, bool>,
    /// Declared group visibility by display name; `None` marks a name two
    /// groups share with different states, so it cannot identify a group.
    names: BTreeMap<String, Option<bool>>,
    /// `/BaseState`, applied to a direct OCG dictionary that matches no group.
    base_visible: bool,
}

impl OcState {
    /// Read the default configuration; `None` when the document declares no
    /// optional content, in which case nothing is ever gated.
    pub(crate) fn from_document(document: &Document) -> Option<Self> {
        let content = document.optional_content().ok().flatten()?;
        if content.groups.is_empty() {
            return None;
        }
        let base_visible = !matches!(content.base_state, OptionalContentBaseState::Off);
        let mut groups = BTreeMap::new();
        let mut names: BTreeMap<String, Option<bool>> = BTreeMap::new();
        for group in &content.groups {
            groups.insert(group.id.number, group.visible_by_default);
            if let Some(name) = &group.name {
                let slot = names.entry(name.clone());
                match slot {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(Some(group.visible_by_default));
                    }
                    std::collections::btree_map::Entry::Occupied(mut entry) => {
                        if *entry.get() != Some(group.visible_by_default) {
                            entry.insert(None);
                        }
                    }
                }
            }
        }
        Some(Self {
            groups,
            names,
            base_visible,
        })
    }

    /// Whether a `BDC`/`BMC` sequence is visible in the default configuration.
    pub(crate) fn allows_marked_content(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        operands: &[Object],
    ) -> bool {
        let Some(dict) = property_dictionary(document, resources, operands) else {
            return true;
        };
        self.allows_property_dict(document, resources, &dict, 0)
    }

    /// Whether an XObject carrying `/OC` is visible in the default
    /// configuration.
    pub(crate) fn allows_xobject(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        dict: &Dictionary,
    ) -> bool {
        dict.get(b"OC")
            .is_none_or(|oc| self.allows_value(document, resources, oc, 0))
    }

    /// Whether an annotation carrying `/OC` is visible in the default
    /// configuration (12.5.2); a hidden annotation is skipped as if absent.
    pub(crate) fn allows_annotation(&self, document: &Document, dict: &Dictionary) -> bool {
        dict.get(b"OC")
            .is_none_or(|oc| self.allows_value(document, None, oc, 0))
    }

    fn allows_property_dict(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        dict: &Dictionary,
        depth: usize,
    ) -> bool {
        if let Some(oc) = dict.get(b"OC") {
            return self.allows_value(document, resources, oc, depth + 1);
        }
        if is_oc_dictionary(document, dict) {
            return self.allows_dictionary(document, resources, dict, None, depth);
        }
        true
    }

    /// The `/OC` operand: reference, direct dictionary, array or name.
    fn allows_value(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        value: &Object,
        depth: usize,
    ) -> bool {
        if depth > MAX_PROPERTY_DEPTH {
            return true;
        }
        match value {
            Object::Array(items) => items
                .iter()
                .all(|item| self.allows_value(document, resources, item, depth + 1)),
            Object::Name(name) => match property_resource(document, resources, name) {
                Some(Object::Dictionary(dict)) => {
                    self.allows_property_dict(document, resources, &dict, depth + 1)
                }
                _ => true,
            },
            Object::Reference(id) => {
                if let Some(visible) = self.groups.get(&id.number) {
                    return *visible;
                }
                let Some(resolved) = resolve_chain(document, value) else {
                    // A missing reference names no hidden group.
                    return true;
                };
                match resolved {
                    Object::Dictionary(dict) => {
                        self.allows_dictionary(document, resources, &dict, Some(*id), depth)
                    }
                    Object::Array(items) => items
                        .iter()
                        .all(|item| self.allows_value(document, resources, item, depth + 1)),
                    _ => true,
                }
            }
            Object::Dictionary(dict) => {
                self.allows_dictionary(document, resources, dict, None, depth)
            }
            _ => true,
        }
    }

    fn allows_dictionary(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        dict: &Dictionary,
        id: Option<ObjectId>,
        depth: usize,
    ) -> bool {
        if let Some(oc) = dict.get(b"OC") {
            return self.allows_value(document, resources, oc, depth + 1);
        }
        if dict.get(b"OCGs").is_some() {
            return self.allows_membership(document, dict, depth);
        }
        if let Some(id) = id {
            return self.groups.get(&id.number).copied().unwrap_or(true);
        }
        if is_ocg_dictionary(document, dict) {
            return self.direct_group_visible(document, dict);
        }
        true
    }

    /// `/Type /OCMD`: `/OCGs` members combined by the `/P` policy.
    fn allows_membership(&self, document: &Document, dict: &Dictionary, depth: usize) -> bool {
        let Some(value) = dict.get(b"OCGs") else {
            return true;
        };
        let Some(Object::Array(items)) = resolve_chain(document, value) else {
            return true;
        };
        let states: Vec<bool> = items
            .iter()
            .map(|item| self.allows_value(document, None, item, depth + 1))
            .collect();
        let policy = dict
            .get(b"P")
            .and_then(|value| resolve_chain(document, value))
            .and_then(|value| value.as_name().map(<[u8]>::to_vec));
        match policy.as_deref() {
            Some(b"AllOn") => states.iter().all(|visible| *visible),
            Some(b"AllOff") => states.iter().all(|visible| !*visible),
            Some(b"AnyOff") => states.iter().any(|visible| !*visible),
            // `/AnyOn` is the standard's default policy.
            _ => states.iter().any(|visible| *visible),
        }
    }

    /// A direct OCG dictionary cannot be named by `/ON` or `/OFF`; match its
    /// display name to a declared group when possible, else use `/BaseState`.
    fn direct_group_visible(&self, document: &Document, dict: &Dictionary) -> bool {
        if let Some(name) = dict.get(b"Name")
            && let Some(Object::String(name)) = resolve_chain(document, name)
            && let Some(visibility) = self.names.get(&name.text_value())
        {
            return visibility.unwrap_or(self.base_visible);
        }
        self.base_visible
    }
}

/// The property list a `BDC` carries: `BDC tag props`, where `props` is an
/// inline dictionary or a name in `/Resources /Properties`.
pub(crate) fn property_dictionary(
    document: &Document,
    resources: Option<&Dictionary>,
    operands: &[Object],
) -> Option<Dictionary> {
    if operands.len() < 2 {
        return None;
    }
    match operands.last()? {
        Object::Dictionary(dict) => Some(dict.clone()),
        Object::Name(name) => match property_resource(document, resources, name)? {
            Object::Dictionary(dict) => Some(dict),
            _ => None,
        },
        _ => None,
    }
}

/// Look `name` up in the resource dictionary's `/Properties` dictionary.
fn property_resource(
    document: &Document,
    resources: Option<&Dictionary>,
    name: &[u8],
) -> Option<Object> {
    let properties = resolve_chain(document, resources?.get(b"Properties")?)?;
    let Object::Dictionary(properties) = properties else {
        return None;
    };
    resolve_chain(document, properties.get(name)?)
}

fn is_ocg_dictionary(document: &Document, dict: &Dictionary) -> bool {
    matches!(
        dict.get(b"Type")
            .and_then(|value| resolve_chain(document, value))
            .as_ref()
            .and_then(Object::as_name),
        Some(b"OCG")
    )
}

fn is_oc_dictionary(document: &Document, dict: &Dictionary) -> bool {
    is_ocg_dictionary(document, dict)
        || dict.get(b"OCGs").is_some()
        || matches!(
            dict.get(b"Type")
                .and_then(|value| resolve_chain(document, value))
                .as_ref()
                .and_then(Object::as_name),
            Some(b"OCMD")
        )
}

/// Follow indirect references with a bounded depth, returning `None` on a
/// cycle, excessive depth or a missing object.
fn resolve_chain(document: &Document, object: &Object) -> Option<Object> {
    let mut current = object.clone();
    let mut seen: Vec<u32> = Vec::new();
    for _ in 0..MAX_OC_DEPTH {
        match current {
            Object::Reference(id) => {
                if seen.contains(&id.number) {
                    return None;
                }
                seen.push(id.number);
                current = document.get_object(id).ok()?;
            }
            other => return Some(other),
        }
    }
    None
}
