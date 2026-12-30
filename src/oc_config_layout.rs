//! Optional content configuration layout entries (§8.11.4.3, Table 100).
//!
//! A configuration dictionary may order its groups in `/Order` (including
//! nested heading or separator arrays), group them into radio-button arrays in
//! `/RBGroups`, mark groups the user may not toggle in `/Locked`, and choose a
//! `/ListMode`.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_config_layout_rules::{
    MAX_OC_LAYOUT_ENTRIES, MAX_OC_ORDER_DEPTH, check_declared_layout, take_layout_entry,
    validate_layout,
};
use crate::optional_content::{MAX_OC_ENTRIES, MAX_OC_STRING_BYTES};

/// The `/ListMode` entry of an optional content configuration (§8.11.4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OptionalContentListMode {
    /// `/AllPages`: list the groups on every page (the default).
    #[default]
    AllPages,
    /// `/VisiblePages`: list only groups used on visible pages.
    VisiblePages,
}

/// One entry of an optional content configuration `/Order` array
/// (§8.11.4.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OcOrderEntry {
    /// One optional content group reference.
    Group(ObjectId),
    /// A nested array of entries, representing a heading or separator.
    Array(Vec<OcOrderEntry>),
}

/// The layout entries of an optional content configuration (§8.11.4.3).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OptionalContentLayout {
    /// `/Order`: display order with nested heading or separator arrays.
    pub order: Vec<OcOrderEntry>,
    /// `/RBGroups`: radio-button group arrays where at most one group is on.
    pub rbgroups: Vec<Vec<ObjectId>>,
    /// `/Locked`: groups whose state the user may not change.
    pub locked: Vec<ObjectId>,
    /// `/ListMode`.
    pub list_mode: OptionalContentListMode,
}

impl Document {
    /// Read `/Order`, `/RBGroups`, `/Locked` and `/ListMode` of the named
    /// configuration in `/OCProperties /Configs` (§8.11.4.3).
    ///
    /// `/Order` entries may be nested arrays; group ids must name declared
    /// `/OCGs` entries and may not repeat in `/Order` or `/Locked` or overlap
    /// between `/RBGroups` groups. Unknown `/ListMode` names, nesting deeper
    /// than 64 levels, more than 4096 layout entries and a missing
    /// configuration are refused.
    pub fn optional_content_configuration_layout(
        &self,
        name: &str,
    ) -> Result<OptionalContentLayout> {
        let (properties, config) = self.find_configuration(name)?;
        self.read_layout(&properties, &config)
    }

    /// Read the layout entries of the configuration the document starts from:
    /// `/OCProperties /D`, or the `/Configs` entry `/D`'s `/AS` selects
    /// (§8.11.4.3).
    ///
    /// Returns the default layout when no `/D` configuration exists. The same
    /// validation and bounds as
    /// [`optional_content_configuration_layout`](Self::optional_content_configuration_layout)
    /// apply.
    pub fn optional_content_default_layout(&self) -> Result<OptionalContentLayout> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OCProperties") else {
            return Ok(OptionalContentLayout::default());
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Dictionary(properties) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(OptionalContentLayout::default());
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };
        let Some(config) = self.oc_config(&properties)? else {
            return Ok(OptionalContentLayout::default());
        };
        self.read_layout(&properties, &config)
    }

    pub(crate) fn find_configuration(&self, name: &str) -> Result<(Dictionary, Dictionary)> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OCProperties") else {
            return Err(Error::form(
                "the optional content configuration is not declared",
            ));
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Dictionary(properties) = resolved else {
            if matches!(resolved, Object::Null) {
                return Err(Error::form(
                    "the optional content configuration is not declared",
                ));
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };
        let Some(configs) = properties.get(b"Configs") else {
            return Err(Error::form(
                "the optional content configuration is not declared",
            ));
        };
        let resolved = self.resolve_oc(configs)?;
        let Object::Array(configs) = resolved else {
            if matches!(resolved, Object::Null) {
                return Err(Error::form(
                    "the optional content configuration is not declared",
                ));
            }
            return Err(Error::malformed("/OCProperties /Configs must be an array"));
        };
        if configs.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "/OCProperties /Configs entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        for entry in &configs {
            let Object::Dictionary(dict) = self.resolve_oc(entry)? else {
                return Err(Error::malformed(
                    "an optional content configuration must be a dictionary",
                ));
            };
            if self.config_name(&dict)? == name {
                return Ok((properties, dict));
            }
        }
        Err(Error::form(
            "the optional content configuration is not declared",
        ))
    }

    fn config_name(&self, dict: &Dictionary) -> Result<alloc::string::String> {
        let Some(value) = dict.get(b"Name") else {
            return Err(Error::malformed(
                "an optional content configuration needs a /Name",
            ));
        };
        match self.resolve_oc(value)? {
            Object::String(string) => {
                let text = string.text_value();
                if text.len() > MAX_OC_STRING_BYTES {
                    return Err(Error::TooMany {
                        what: "an optional content configuration name",
                        limit: MAX_OC_STRING_BYTES,
                    });
                }
                Ok(text)
            }
            _ => Err(Error::malformed(
                "an optional content configuration /Name must be a string",
            )),
        }
    }

    fn declared_groups(&self, properties: &Dictionary) -> Result<Vec<ObjectId>> {
        let Some(value) = properties.get(b"OCGs") else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Array(entries) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/OCProperties /OCGs must be an array"));
        };
        if entries.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "/OCProperties /OCGs entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        let mut ids = Vec::with_capacity(entries.len());
        for entry in &entries {
            let Object::Reference(id) = entry else {
                return Err(Error::malformed(
                    "/OCProperties /OCGs entry must be an indirect reference",
                ));
            };
            ids.push(*id);
        }
        Ok(ids)
    }

    fn read_layout(
        &self,
        properties: &Dictionary,
        config: &Dictionary,
    ) -> Result<OptionalContentLayout> {
        let list_mode = match config.get(b"ListMode") {
            None => OptionalContentListMode::AllPages,
            Some(value) => match self.resolve_oc(value)? {
                Object::Null => OptionalContentListMode::AllPages,
                Object::Name(name) => match name.as_slice() {
                    b"AllPages" => OptionalContentListMode::AllPages,
                    b"VisiblePages" => OptionalContentListMode::VisiblePages,
                    _ => {
                        return Err(Error::malformed(
                            "optional content configuration /ListMode must be AllPages or VisiblePages",
                        ));
                    }
                },
                _ => {
                    return Err(Error::malformed(
                        "optional content configuration /ListMode must be a name",
                    ));
                }
            },
        };
        let mut budget = MAX_OC_LAYOUT_ENTRIES;
        let order = match config.get(b"Order") {
            None => Vec::new(),
            Some(value) => match self.resolve_oc(value)? {
                Object::Null => Vec::new(),
                Object::Array(items) => self.parse_order_array(&items, 1, &mut budget)?,
                _ => {
                    return Err(Error::malformed(
                        "optional content configuration /Order must be an array",
                    ));
                }
            },
        };
        let rbgroups = match config.get(b"RBGroups") {
            None => Vec::new(),
            Some(value) => match self.resolve_oc(value)? {
                Object::Null => Vec::new(),
                Object::Array(groups) => {
                    if groups.len() > MAX_OC_ENTRIES {
                        return Err(Error::TooMany {
                            what: "optional content configuration /RBGroups entries",
                            limit: MAX_OC_ENTRIES,
                        });
                    }
                    let mut out = Vec::with_capacity(groups.len());
                    for group in &groups {
                        let Object::Array(items) = self.resolve_oc(group)? else {
                            return Err(Error::malformed(
                                "optional content configuration /RBGroups entries must be arrays",
                            ));
                        };
                        let mut ids = Vec::with_capacity(items.len());
                        for item in &items {
                            ids.push(self.parse_group_ref(
                                item,
                                &mut budget,
                                "optional content configuration /RBGroups entries must be indirect references to dictionaries",
                            )?);
                        }
                        out.push(ids);
                    }
                    out
                }
                _ => {
                    return Err(Error::malformed(
                        "optional content configuration /RBGroups must be an array",
                    ));
                }
            },
        };
        let locked = match config.get(b"Locked") {
            None => Vec::new(),
            Some(value) => match self.resolve_oc(value)? {
                Object::Null => Vec::new(),
                Object::Array(items) => {
                    let mut ids = Vec::with_capacity(items.len());
                    for item in &items {
                        ids.push(self.parse_group_ref(
                            item,
                            &mut budget,
                            "optional content configuration /Locked entries must be indirect references to dictionaries",
                        )?);
                    }
                    ids
                }
                _ => {
                    return Err(Error::malformed(
                        "optional content configuration /Locked must be an array",
                    ));
                }
            },
        };
        let layout = OptionalContentLayout {
            order,
            rbgroups,
            locked,
            list_mode,
        };
        validate_layout(&layout)?;
        let declared = self.declared_groups(properties)?;
        check_declared_layout(&layout, &declared)?;
        Ok(layout)
    }

    fn parse_order_array(
        &self,
        items: &[Object],
        depth: usize,
        budget: &mut usize,
    ) -> Result<Vec<OcOrderEntry>> {
        if depth > MAX_OC_ORDER_DEPTH {
            return Err(Error::malformed(
                "the optional content configuration /Order is nested too deeply",
            ));
        }
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            take_layout_entry(budget)?;
            let resolved = self.resolve_oc(item)?;
            match resolved {
                Object::Array(nested) => {
                    out.push(OcOrderEntry::Array(self.parse_order_array(
                        &nested,
                        depth + 1,
                        budget,
                    )?));
                }
                Object::Dictionary(_) => {
                    let Object::Reference(id) = item else {
                        return Err(Error::malformed(
                            "an optional content /Order entry must be an indirect reference or an array",
                        ));
                    };
                    out.push(OcOrderEntry::Group(*id));
                }
                _ => {
                    return Err(Error::malformed(
                        "an optional content /Order entry must be an indirect reference or an array",
                    ));
                }
            }
        }
        Ok(out)
    }

    fn parse_group_ref(
        &self,
        item: &Object,
        budget: &mut usize,
        what: &'static str,
    ) -> Result<ObjectId> {
        take_layout_entry(budget)?;
        let Object::Reference(id) = item else {
            return Err(Error::malformed(what));
        };
        if !matches!(self.resolve_oc(item)?, Object::Dictionary(_)) {
            return Err(Error::malformed(what));
        }
        Ok(*id)
    }
}
