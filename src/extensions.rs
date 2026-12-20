//! Catalog `/Extensions` developer extensions (§7.12).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// One entry in the catalog's `/Extensions` dictionary (§7.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeveloperExtension {
    /// The developer prefix key, e.g. `ADBE`.
    pub developer: String,
    /// `/BaseVersion`, the PDF version the extension builds on.
    pub base_version: Option<String>,
    /// `/ExtensionLevel`, an integer when the entry declares one.
    pub extension_level: Option<i64>,
}

impl Document {
    /// Read the catalog's `/Extensions` dictionary (§7.12).
    ///
    /// Returns an empty list when absent; a non-dictionary `/Extensions` or a
    /// non-dictionary entry is refused.
    pub fn extensions(&self) -> Result<Vec<DeveloperExtension>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"Extensions") else {
            return Ok(Vec::new());
        };
        if let Object::Dictionary(dict) = value
            && dict.entries().len() > 4096
        {
            return Err(Error::TooMany {
                what: "/Extensions entries",
                limit: 4096,
            });
        }
        let Some(resolved) = self.resolve(Some(value))? else {
            return Ok(Vec::new());
        };
        let Object::Dictionary(dict) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/Extensions must be a dictionary"));
        };
        if dict.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/Extensions entries",
                limit: 4096,
            });
        }
        let mut out = Vec::with_capacity(dict.entries().len());
        for (key, value) in dict.entries() {
            let resolved;
            let entry = match value {
                Object::Dictionary(entry) => entry,
                _ => {
                    let Some(Object::Dictionary(entry)) = self.resolve(Some(value))? else {
                        return Err(Error::malformed(
                            "an /Extensions entry must be a dictionary",
                        ));
                    };
                    resolved = entry;
                    &resolved
                }
            };
            let base_version = match entry.get(b"BaseVersion") {
                Some(value) => match self.resolve(Some(value))? {
                    Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            let extension_level = match entry.get(b"ExtensionLevel") {
                Some(value) => self
                    .resolve(Some(value))?
                    .and_then(|value| value.as_integer()),
                None => None,
            };
            out.push(DeveloperExtension {
                developer: crate::caps::bytes(key)?,
                base_version,
                extension_level,
            });
        }
        out.sort_unstable_by(|left, right| left.developer.cmp(&right.developer));
        Ok(out)
    }

    /// Developer prefixes declared in the catalog's `/Extensions` dictionary.
    pub fn extension_developers(&self) -> Result<Vec<String>> {
        Ok(self
            .extensions()?
            .into_iter()
            .map(|extension| extension.developer)
            .collect())
    }

    /// `/BaseVersion` values for each extension, in developer order.
    pub fn extension_base_versions(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .extensions()?
            .into_iter()
            .map(|extension| extension.base_version)
            .collect())
    }

    /// `/ExtensionLevel` values for each extension, in developer order.
    pub fn extension_levels(&self) -> Result<Vec<Option<i64>>> {
        Ok(self
            .extensions()?
            .into_iter()
            .map(|extension| extension.extension_level)
            .collect())
    }
}
