//! Optional content configuration usage applications (§8.11.4.3, Tables 100
//! and 101).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::optional_content::{MAX_OC_CONFIG_ENTRIES, MAX_OC_ENTRIES, oc_name};

/// One entry of a configuration `/AS` usage application array
/// (§8.11.4.3, Table 101).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentUsageApplication {
    /// The `/Event` name that triggers the application.
    pub event: String,
    /// The `/Category` names the application applies to.
    pub categories: Vec<String>,
    /// The optional content group ids listed in `/OCGs`.
    pub groups: Vec<ObjectId>,
}

impl Document {
    /// Read the `/AS` usage application array of the named configuration in
    /// `/OCProperties /Configs` (§8.11.4.3).
    ///
    /// Returns an empty list when the configuration has no `/AS` entry. Each
    /// entry must be a dictionary with a name `/Event`, an optional `/Category`
    /// array of names and an optional `/OCGs` array of indirect references to
    /// dictionaries; more than 4096 applications, more than 4096 entries in a
    /// category or group list, more than 65536 list entries in total, names
    /// longer than 4096 bytes and an undeclared configuration are refused.
    pub fn optional_content_usage_applications(
        &self,
        config_name: &str,
    ) -> Result<Vec<OptionalContentUsageApplication>> {
        let (_, config) = self.find_configuration(config_name)?;
        let Some(value) = config.get(b"AS") else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Array(entries) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed(
                "an optional content configuration /AS must be an array",
            ));
        };
        if entries.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "optional content configuration /AS entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        let mut budget = MAX_OC_CONFIG_ENTRIES;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.read_usage_application(entry, &mut budget)?);
        }
        Ok(out)
    }

    fn read_usage_application(
        &self,
        entry: &Object,
        budget: &mut usize,
    ) -> Result<OptionalContentUsageApplication> {
        let Object::Dictionary(dict) = self.resolve_oc(entry)? else {
            return Err(Error::malformed(
                "an optional content usage application must be a dictionary",
            ));
        };
        let Some(event) = dict.get(b"Event") else {
            return Err(Error::malformed(
                "an optional content usage application needs an /Event",
            ));
        };
        let event = match self.resolve_oc(event)? {
            Object::Name(name) => {
                let event = oc_name(&name)?;
                if event.is_empty() {
                    return Err(Error::malformed(
                        "an optional content usage application /Event must not be empty",
                    ));
                }
                event
            }
            _ => {
                return Err(Error::malformed(
                    "an optional content usage application /Event must be a name",
                ));
            }
        };
        let categories = self.read_usage_names(&dict, b"Category", budget)?;
        let groups = self.read_usage_groups(&dict, budget)?;
        Ok(OptionalContentUsageApplication {
            event,
            categories,
            groups,
        })
    }

    fn read_usage_names(
        &self,
        dict: &Dictionary,
        key: &[u8],
        budget: &mut usize,
    ) -> Result<Vec<String>> {
        let Some(value) = dict.get(key) else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Array(entries) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed(
                "an optional content usage application /Category must be an array",
            ));
        };
        if entries.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "optional content usage application /Category entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        take_usage_budget(budget, entries.len())?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            match self.resolve_oc(entry)? {
                Object::Name(name) => {
                    let category = oc_name(&name)?;
                    if category.is_empty() {
                        return Err(Error::malformed(
                            "an optional content usage application /Category entry must not be empty",
                        ));
                    }
                    out.push(category);
                }
                _ => {
                    return Err(Error::malformed(
                        "an optional content usage application /Category entry must be a name",
                    ));
                }
            }
        }
        Ok(out)
    }

    fn read_usage_groups(&self, dict: &Dictionary, budget: &mut usize) -> Result<Vec<ObjectId>> {
        let Some(value) = dict.get(b"OCGs") else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Array(entries) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed(
                "an optional content usage application /OCGs must be an array",
            ));
        };
        if entries.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "optional content usage application /OCGs entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        take_usage_budget(budget, entries.len())?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let Object::Reference(id) = entry else {
                return Err(Error::malformed(
                    "an optional content usage application /OCGs entry must be an indirect reference",
                ));
            };
            let Object::Dictionary(_) = self.resolve_oc(entry)? else {
                return Err(Error::malformed(
                    "an optional content usage application /OCGs reference must name a dictionary",
                ));
            };
            out.push(*id);
        }
        Ok(out)
    }
}

fn take_usage_budget(budget: &mut usize, count: usize) -> Result<()> {
    if count > *budget {
        return Err(Error::TooMany {
            what: "optional content usage application list entries",
            limit: MAX_OC_CONFIG_ENTRIES,
        });
    }
    *budget -= count;
    Ok(())
}
