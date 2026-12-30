//! Portfolio collection item values `/CI` in file specifications (§7.11.4.1,
//! Tables 43 and 45; §12.3.5).
//!
//! A file specification's `/CI` dictionary holds one entry per collection
//! schema field: the key is the field name and the value is its text. Read
//! with [`Document::collection_item_values`] and written with
//! [`MutableDocument::set_collection_item_value`](crate::MutableDocument::set_collection_item_value).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum `/CI` entries accepted in one file specification.
pub(crate) const MAX_ITEM_ENTRIES: usize = 4096;

/// The collection item values of one embedded file (§7.11.4.1, Table 45).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionItemValues {
    /// The embedded file's name from the `/EmbeddedFiles` name tree, which
    /// identifies the file specification.
    pub file_spec: String,
    /// The indirect object id of the file specification dictionary.
    pub object: ObjectId,
    /// The `/CI` key/value entries, ordered by key.
    pub values: Vec<CollectionItemValue>,
}

/// One `/CI` key/value entry: a portfolio schema field name and its text
/// (§7.11.4.1, Table 45).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionItemValue {
    /// The field key (a schema dictionary name).
    pub key: String,
    /// The field value text.
    pub value: String,
}

/// Validate a `/CI` field key.
pub(crate) fn validate_key(key: &str) -> Result<()> {
    if key.is_empty() {
        return Err(Error::malformed("a collection item key must not be empty"));
    }
    caps::check_text(key)
}

/// Validate a `/CI` field value.
pub(crate) fn validate_value(value: &str) -> Result<()> {
    caps::check_text(value)
}

fn read_ci(document: &Document, spec: &Dictionary) -> Result<Vec<CollectionItemValue>> {
    let Some(value) = spec.get(b"CI") else {
        return Ok(Vec::new());
    };
    let dict = match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => return Ok(Vec::new()),
        Some(Object::Dictionary(dict)) => dict,
        _ => return Err(Error::malformed("/CI must be a dictionary")),
    };
    if dict.entries().len() > MAX_ITEM_ENTRIES {
        return Err(Error::TooMany {
            what: "collection item entries",
            limit: MAX_ITEM_ENTRIES,
        });
    }
    let mut values = Vec::with_capacity(dict.entries().len());
    for (raw_key, value) in dict.entries() {
        let key = caps::bytes(raw_key)?;
        validate_key(&key)?;
        let text = match document.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => caps::text(&string)?,
            _ => {
                return Err(Error::malformed("a collection item value must be a string"));
            }
        };
        validate_value(&text)?;
        values.push(CollectionItemValue { key, value: text });
    }
    values.sort_by(|left, right| left.key.as_bytes().cmp(right.key.as_bytes()));
    Ok(values)
}

impl Document {
    /// Read the `/CI` collection item values of every embedded file
    /// (§7.11.4.1, Table 45; §12.3.5).
    ///
    /// Returns one entry per embedded file, ordered by the file's name in the
    /// `/EmbeddedFiles` name tree, with the file's object id preserved for
    /// identity. A file specification without `/CI` yields an empty `values`
    /// list. A non-dictionary `/CI`, an empty or oversized key, a non-string
    /// value, an oversized value and more than 4096 entries are refused.
    pub fn collection_item_values(&self) -> Result<Vec<CollectionItemValues>> {
        let mut files = self.embedded_files()?;
        files.sort_by(|left, right| left.name.as_bytes().cmp(right.name.as_bytes()));
        let mut out = Vec::with_capacity(files.len());
        for file in files {
            let Object::Dictionary(spec) = self.get_object(file.id)? else {
                return Err(Error::malformed(
                    "an embedded file /Filespec is not a dictionary",
                ));
            };
            let values = read_ci(self, &spec)?;
            out.push(CollectionItemValues {
                file_spec: file.name,
                object: file.id,
                values,
            });
        }
        Ok(out)
    }
}
