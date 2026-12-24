//! Catalog `/Requirements` document requirements (PDF 2.0 §12.11).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// One requirement dictionary from the catalog's `/Requirements` array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRequirement {
    /// `/Type`, usually `Requirement`.
    pub requirement_type: Option<String>,
    /// `/S`, the requirement subtype name.
    pub subtype: String,
    /// `/V`, the requirement's version string.
    pub version: Option<String>,
    /// `/Info`, a human-readable description.
    pub info: Option<String>,
}

impl Document {
    /// The catalog's `/Requirements` array (§12.11), in declaration order.
    ///
    /// Returns an empty list when absent; a non-array entry or a requirement
    /// entry without a dictionary is refused.
    pub fn requirements(&self) -> Result<Vec<DocumentRequirement>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"Requirements") else {
            return Ok(Vec::new());
        };
        let owned;
        let items: &[Object] = match value {
            Object::Array(items) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "/Requirements entries",
                        limit: 4096,
                    });
                }
                items.as_slice()
            }
            Object::Reference(id) => match self.get_object(*id)? {
                Object::Null => return Ok(Vec::new()),
                Object::Array(items) => {
                    if items.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "/Requirements entries",
                            limit: 4096,
                        });
                    }
                    owned = items;
                    owned.as_slice()
                }
                _ => return Err(Error::malformed("/Requirements must be an array")),
            },
            Object::Null => return Ok(Vec::new()),
            _ => return Err(Error::malformed("/Requirements must be an array")),
        };
        let text = |dict: &Dictionary, key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            Ok(match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                _ => None,
            })
        };
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(item))? else {
                return Err(Error::malformed(
                    "a /Requirements entry must be a dictionary",
                ));
            };
            if dict.entries().len() > 4096 {
                return Err(Error::TooMany {
                    what: "/Requirements entry dictionary entries",
                    limit: 4096,
                });
            }
            let subtype =
                text(&dict, b"S")?.ok_or(Error::malformed("a /Requirements entry needs /S"))?;
            out.push(DocumentRequirement {
                requirement_type: text(&dict, b"Type")?,
                subtype,
                version: text(&dict, b"V")?,
                info: text(&dict, b"Info")?,
            });
        }
        Ok(out)
    }

    /// Number of catalog `/Requirements` entries.
    pub fn requirement_count(&self) -> Result<usize> {
        Ok(self.requirements()?.len())
    }

    /// `/Requirements` subtype names in declaration order.
    pub fn requirement_subtypes(&self) -> Result<Vec<String>> {
        Ok(self
            .requirements()?
            .into_iter()
            .map(|requirement| requirement.subtype)
            .collect())
    }

    /// `/Type` names for each requirement, `None` when absent.
    pub fn requirement_types(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .requirements()?
            .into_iter()
            .map(|requirement| requirement.requirement_type)
            .collect())
    }

    /// `/Info` descriptions for each requirement, `None` when absent.
    pub fn requirement_infos(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .requirements()?
            .into_iter()
            .map(|requirement| requirement.info)
            .collect())
    }

    /// `/V` version strings for each requirement, `None` when absent.
    pub fn requirement_versions(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .requirements()?
            .into_iter()
            .map(|requirement| requirement.version)
            .collect())
    }
}
