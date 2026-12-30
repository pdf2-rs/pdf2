//! `/CI` collection item value authoring in embedded-file specifications
//! (§7.11.4.1, Table 45; §12.3.5).

use super::attachment_edit::{catalog_state, embedded_entries, resolve_top};
use crate::caps;
use crate::collection_items::{MAX_ITEM_ENTRIES, validate_key, validate_value};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};
use alloc::vec::Vec;

fn pdf_text(text: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Object::String(string)
}

impl MutableDocument {
    /// Set or remove one `/CI` collection item value in an embedded file's
    /// `/Filespec` (§7.11.4.1, Table 45; §12.3.5).
    ///
    /// Looks up the embedded file specification named `file_name` in the
    /// catalog's `/Names /EmbeddedFiles` name tree, refusing a missing or
    /// duplicated name. The `/CI` dictionary is created when absent and its
    /// unrelated entries, as well as every other file specification entry, are
    /// preserved. `None` removes `key` and removes `/CI` itself when it becomes
    /// empty. An empty or oversized key, an oversized value and more than 4096
    /// entries are refused before the overlay changes.
    pub fn set_collection_item_value(
        &mut self,
        file_name: &str,
        key: &str,
        value: Option<&str>,
    ) -> Result<()> {
        validate_key(key)?;
        if let Some(value) = value {
            validate_value(value)?;
        }
        if file_name.is_empty() {
            return Err(Error::malformed("an embedded file name must not be empty"));
        }
        caps::check_text(file_name)?;
        let (_, _, names) = catalog_state(self)?;
        let entries = embedded_entries(self, &names)?;
        let mut matches = entries.iter().filter(|(name, _)| name == file_name);
        let spec_id = matches
            .next()
            .map(|(_, id)| *id)
            .ok_or_else(|| Error::malformed("no embedded file with that name"))?;
        if matches.next().is_some() {
            return Err(Error::malformed(
                "an embedded file name is duplicated in the name tree",
            ));
        }
        let mut spec = self
            .get_object(spec_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("an embedded file /Filespec is not a dictionary"))?;
        let mut ci = match spec.get(b"CI") {
            None => Dictionary::new(),
            Some(value) => match resolve_top(self, value)? {
                Object::Dictionary(dict) => dict,
                Object::Null => Dictionary::new(),
                _ => return Err(Error::malformed("/CI must be a dictionary")),
            },
        };
        if ci.entries().len() > MAX_ITEM_ENTRIES {
            return Err(Error::TooMany {
                what: "collection item entries",
                limit: MAX_ITEM_ENTRIES,
            });
        }
        match value {
            Some(text) => {
                if !ci.contains_key(key.as_bytes()) && ci.entries().len() >= MAX_ITEM_ENTRIES {
                    return Err(Error::TooMany {
                        what: "collection item entries",
                        limit: MAX_ITEM_ENTRIES,
                    });
                }
                ci.insert(key.as_bytes().to_vec(), pdf_text(text));
            }
            None => {
                ci.remove(key.as_bytes());
            }
        }
        if ci.is_empty() {
            spec.remove(b"CI");
        } else {
            spec.insert("CI", Object::Dictionary(ci));
        }
        self.set_object(spec_id, Object::Dictionary(spec));
        Ok(())
    }

    /// Remove one `/CI` collection item value from an embedded file's
    /// `/Filespec`, removing `/CI` when it becomes empty (§7.11.4.1).
    ///
    /// Equivalent to [`set_collection_item_value`](Self::set_collection_item_value)
    /// with `None`; refuses a missing or duplicated file name, an empty or
    /// oversized key and a malformed `/CI`.
    pub fn clear_collection_item_value(&mut self, file_name: &str, key: &str) -> Result<()> {
        self.set_collection_item_value(file_name, key, None)
    }
}
