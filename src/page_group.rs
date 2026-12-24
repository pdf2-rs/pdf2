//! Page transparency group dictionary `/Group` (§11.4, Table 57).

use alloc::string::String;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_GROUP_NAME_BYTES: usize = 4096;

/// A page's `/Group` transparency group attributes (§11.4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageGroup {
    /// `/CS` group colour space name, when present.
    pub color_space: Option<String>,
    /// `/I` isolated group flag.
    pub isolated: bool,
    /// `/K` knockout group flag.
    pub knockout: bool,
}

pub(crate) fn dictionary(group: &PageGroup) -> Result<Dictionary> {
    if let Some(space) = &group.color_space {
        if space.is_empty() || space.as_bytes().contains(&0) {
            return Err(Error::malformed("a page group /CS name must not be empty"));
        }
        if space.len() > MAX_GROUP_NAME_BYTES {
            return Err(Error::TooMany {
                what: "a page group /CS name",
                limit: MAX_GROUP_NAME_BYTES,
            });
        }
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Group"));
    dict.insert("S", Object::name("Transparency"));
    if let Some(space) = &group.color_space {
        dict.insert("CS", Object::name(space.as_str()));
    }
    if group.isolated {
        dict.insert("I", Object::Boolean(true));
    }
    if group.knockout {
        dict.insert("K", Object::Boolean(true));
    }
    Ok(dict)
}

impl Document {
    /// Read page `index`'s `/Group` transparency group attributes (§11.4).
    ///
    /// Returns `None` when the page has no `/Group`. A group whose `/S` is
    /// missing or not `Transparency`, has a non-name `/CS`, non-boolean
    /// `/I`/`/K` or more than 4096 entries is refused.
    pub fn page_group(&self, index: usize) -> Result<Option<PageGroup>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        let binding = self.get_object(id)?;
        let dict = binding
            .as_dict()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let Some(value) = dict.get(b"Group") else {
            return Ok(None);
        };
        let group = match self.resolve_shallow(Some(value))? {
            Some(Object::Dictionary(group)) => group,
            Some(Object::Null) | None => return Ok(None),
            _ => return Err(Error::malformed("/Group must be a dictionary")),
        };
        if group.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/Group entries",
                limit: 4096,
            });
        }
        match group.get(b"S") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) if name.as_slice() == b"Transparency" => {}
                _ => {
                    return Err(Error::malformed("page /Group /S must be /Transparency"));
                }
            },
            None => return Err(Error::malformed("page /Group is missing /S")),
        }
        let color_space = match group.get(b"CS") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Null) | None => None,
                Some(Object::Name(name)) => {
                    if name.is_empty() {
                        return Err(Error::malformed("a page group /CS name must not be empty"));
                    }
                    if name.len() > MAX_GROUP_NAME_BYTES {
                        return Err(Error::TooMany {
                            what: "a page group /CS name",
                            limit: MAX_GROUP_NAME_BYTES,
                        });
                    }
                    Some(String::from_utf8_lossy(&name).into_owned())
                }
                _ => return Err(Error::malformed("page group /CS must be a name")),
            },
        };
        let flag = |key: &[u8]| -> Result<bool> {
            match group.get(key) {
                None => Ok(false),
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Boolean(flag)) => Ok(flag),
                    Some(Object::Null) | None => Ok(false),
                    _ => Err(Error::malformed("page group flags must be boolean")),
                },
            }
        };
        Ok(Some(PageGroup {
            color_space,
            isolated: flag(b"I")?,
            knockout: flag(b"K")?,
        }))
    }
}
