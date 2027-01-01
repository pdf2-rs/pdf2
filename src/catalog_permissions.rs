//! Catalog `/Perms` permissions dictionary (ISO 32000-2 §7.7.2 Table 28,
//! §12.8).

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_ENTRIES: usize = 4096;

/// Raw entries of the catalog's `/Perms` permissions dictionary (§7.7.2
/// Table 28, §12.8).
///
/// Each field keeps the [`Object`] written in the dictionary, so a direct
/// signature dictionary and an indirect reference to one are both preserved.
/// A present entry must be a dictionary or a reference resolving to one.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogPermissions {
    /// The raw `/DocMDP` entry, a document-modification signature dictionary
    /// or a reference to one.
    pub doc_mdp: Option<Object>,
    /// The raw `/UR3` entry, a usage-rights signature dictionary or a
    /// reference to one (PDF 1.6 and later).
    pub usage_rights: Option<Object>,
    /// The raw `/UR` entry, the PDF 1.5 usage-rights signature dictionary or
    /// a reference to one.
    pub usage_rights_pdf15: Option<Object>,
    /// The raw `/CR` entry, a certification dictionary or a reference to one.
    pub certification: Option<Object>,
}

fn resolve_entry(
    document: &Document,
    perms: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Object>> {
    let Some(value) = perms.get(key) else {
        return Ok(None);
    };
    match crate::indirect::resolve_chain(document, value)? {
        Some(Object::Dictionary(_)) => Ok(Some(value.clone())),
        None => Ok(None),
        _ => Err(Error::malformed(what)),
    }
}

impl Document {
    /// Read the catalog's `/Perms` permissions dictionary (§7.7.2 Table 28,
    /// §12.8).
    ///
    /// Returns `None` when the catalog has no `/Perms` entry or it is null.
    /// A non-dictionary `/Perms`, a present entry that is neither a dictionary
    /// nor a reference to one, or more than 4096 entries are refused.
    pub fn catalog_permissions(&self) -> Result<Option<CatalogPermissions>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::malformed(
                    "trailer /Root must be an indirect reference",
                ));
            }
        };
        let Some(value) = self.with_object(root, |object| {
            let dict = match object {
                Object::Dictionary(dict) => dict,
                _ => return Err(Error::malformed("catalog /Root is not a dictionary")),
            };
            Ok(dict.get(b"Perms").cloned())
        })?
        else {
            return Ok(None);
        };
        let owned;
        let perms: &Dictionary = match &value {
            Object::Dictionary(dict) => dict,
            _ => match crate::indirect::resolve_chain(self, &value)? {
                Some(Object::Dictionary(dict)) => {
                    owned = dict;
                    &owned
                }
                None => return Ok(None),
                _ => return Err(Error::malformed("/Perms must be a dictionary")),
            },
        };
        if perms.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "/Perms entries",
                limit: MAX_ENTRIES,
            });
        }
        Ok(Some(CatalogPermissions {
            doc_mdp: resolve_entry(
                self,
                perms,
                b"DocMDP",
                "a /Perms /DocMDP entry must be a dictionary",
            )?,
            usage_rights: resolve_entry(
                self,
                perms,
                b"UR3",
                "a /Perms /UR3 entry must be a dictionary",
            )?,
            usage_rights_pdf15: resolve_entry(
                self,
                perms,
                b"UR",
                "a /Perms /UR entry must be a dictionary",
            )?,
            certification: resolve_entry(
                self,
                perms,
                b"CR",
                "a /Perms /CR entry must be a dictionary",
            )?,
        }))
    }
}
