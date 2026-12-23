//! Portfolio collection dictionary `/Collection` (§12.3.5).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_ENTRIES: usize = 4096;
const MAX_NAME_BYTES: usize = 4096;

/// The catalog's `/Collection` dictionary (§12.3.5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Collection {
    /// `/View` initial view: `D` details, `T` tile or `H` hidden.
    pub view: Option<String>,
    /// `/Sort` sort dictionary.
    pub sort: Option<CollectionSort>,
    /// `/Schema` field descriptions, ordered by key.
    pub fields: Vec<CollectionField>,
}

/// The `/Collection /Sort` dictionary (§12.3.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionSort {
    /// `/S` field key to sort by.
    pub key: String,
    /// `/A` ascending flag; default `true`.
    pub ascending: bool,
}

/// One `/Collection /Schema` field dictionary (§12.3.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionField {
    /// The field key (the schema dictionary entry's key).
    pub name: String,
    /// `/Subtype`: `S` string, `D` date or `N` number.
    pub subtype: String,
    /// `/Order` display order, when present.
    pub order: Option<i64>,
    /// `/ReadOnly` flag.
    pub read_only: bool,
    /// `/Hidden` flag.
    pub hidden: bool,
    /// `/Editable` flag.
    pub editable: bool,
}

fn resolve_dict(
    document: &Document,
    value: &Object,
    what: &'static str,
) -> Result<Option<Dictionary>> {
    match document.resolve_shallow(Some(value))? {
        Some(Object::Dictionary(dict)) => Ok(Some(dict)),
        Some(Object::Null) | None => Ok(None),
        _ => Err(Error::malformed(what)),
    }
}

fn item_name(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<String> {
    let value = dict.get(key).ok_or_else(|| Error::malformed(what))?;
    match document.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) if !name.is_empty() => {
            if name.len() > MAX_NAME_BYTES {
                return Err(Error::TooMany {
                    what,
                    limit: MAX_NAME_BYTES,
                });
            }
            Ok(String::from_utf8_lossy(&name).into_owned())
        }
        _ => Err(Error::malformed(what)),
    }
}

fn flag(document: &Document, dict: &Dictionary, key: &[u8], default: bool) -> Result<bool> {
    match dict.get(key) {
        None => Ok(default),
        Some(value) => match document.resolve_shallow(Some(value))? {
            Some(Object::Boolean(flag)) => Ok(flag),
            Some(Object::Null) | None => Ok(default),
            _ => Err(Error::malformed("a collection flag must be boolean")),
        },
    }
}

impl Document {
    /// Read the catalog's `/Collection` dictionary (§12.3.5).
    ///
    /// Returns `None` when the catalog has no `/Collection`. Malformed
    /// dictionaries, schema fields, types and more than 4096 entries are
    /// refused.
    pub fn collection(&self) -> Result<Option<Collection>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"Collection") else {
            return Ok(None);
        };
        let Some(dict) = resolve_dict(self, value, "/Collection must be a dictionary")? else {
            return Ok(None);
        };
        if dict.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "/Collection entries",
                limit: MAX_ENTRIES,
            });
        }
        let view = match dict.get(b"View") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) if !name.is_empty() => {
                    if name.len() > MAX_NAME_BYTES {
                        return Err(Error::TooMany {
                            what: "/Collection /View",
                            limit: MAX_NAME_BYTES,
                        });
                    }
                    Some(String::from_utf8_lossy(&name).into_owned())
                }
                Some(Object::Null) | None => None,
                _ => return Err(Error::malformed("/Collection /View must be a name")),
            },
        };
        let sort = match dict.get(b"Sort") {
            None => None,
            Some(value) => {
                match resolve_dict(self, value, "/Collection /Sort must be a dictionary")? {
                    None => None,
                    Some(sort) => {
                        if sort.entries().len() > MAX_ENTRIES {
                            return Err(Error::TooMany {
                                what: "/Collection /Sort entries",
                                limit: MAX_ENTRIES,
                            });
                        }
                        Some(CollectionSort {
                            key: item_name(self, &sort, b"S", "/Collection /Sort needs /S")?,
                            ascending: flag(self, &sort, b"A", true)?,
                        })
                    }
                }
            }
        };
        let fields = match dict.get(b"Schema") {
            None => Vec::new(),
            Some(value) => {
                match resolve_dict(self, value, "/Collection /Schema must be a dictionary")? {
                    None => Vec::new(),
                    Some(schema) => {
                        if schema.entries().len() > MAX_ENTRIES {
                            return Err(Error::TooMany {
                                what: "/Collection /Schema entries",
                                limit: MAX_ENTRIES,
                            });
                        }
                        let mut fields = Vec::with_capacity(schema.entries().len());
                        for (name, value) in schema.entries() {
                            if name.is_empty() {
                                return Err(Error::malformed("a collection field name is empty"));
                            }
                            if name.len() > MAX_NAME_BYTES {
                                return Err(Error::TooMany {
                                    what: "a collection field name",
                                    limit: MAX_NAME_BYTES,
                                });
                            }
                            let Some(field_dict) = resolve_dict(
                                self,
                                value,
                                "a collection field must be a dictionary",
                            )?
                            else {
                                return Err(Error::malformed(
                                    "a collection field must be a dictionary",
                                ));
                            };
                            if field_dict.entries().len() > MAX_ENTRIES {
                                return Err(Error::TooMany {
                                    what: "collection field entries",
                                    limit: MAX_ENTRIES,
                                });
                            }
                            let subtype = match field_dict.get(b"Subtype") {
                                None => String::from("S"),
                                Some(_) => item_name(
                                    self,
                                    &field_dict,
                                    b"Subtype",
                                    "a collection field /Subtype must be a name",
                                )?,
                            };
                            if !matches!(subtype.as_str(), "S" | "D" | "N") {
                                return Err(Error::malformed(
                                    "a collection field /Subtype must be S, D or N",
                                ));
                            }
                            let order = match field_dict.get(b"Order") {
                                None => None,
                                Some(value) => match self.resolve_shallow(Some(value))? {
                                    Some(Object::Integer(number)) => Some(number),
                                    Some(Object::Null) | None => None,
                                    _ => {
                                        return Err(Error::malformed(
                                            "a collection field /Order must be an integer",
                                        ));
                                    }
                                },
                            };
                            fields.push(CollectionField {
                                name: String::from_utf8_lossy(name).into_owned(),
                                subtype,
                                order,
                                read_only: flag(self, &field_dict, b"ReadOnly", false)?,
                                hidden: flag(self, &field_dict, b"Hidden", false)?,
                                editable: flag(self, &field_dict, b"Editable", false)?,
                            });
                        }
                        fields
                    }
                }
            }
        };
        Ok(Some(Collection { view, sort, fields }))
    }
}
