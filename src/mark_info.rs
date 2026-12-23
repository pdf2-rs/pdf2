//! Mark information dictionary (§14.7.1).

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// The catalog's `/MarkInfo` dictionary (§14.7.1, Table 321).
///
/// Absent flags read as `false`; the writer omits false flags so the
/// dictionary disappears when every flag is false.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkInfo {
    /// `/Marked`: the document conforms to the tagged PDF conventions.
    pub marked: bool,
    /// `/Suspects`: content may be marked but is not guaranteed tagged.
    pub suspects: bool,
    /// `/UserProperties`: the document uses user-defined property lists.
    pub user_properties: bool,
}

const MAX_MARK_INFO_ENTRIES: usize = 4096;

/// Write the three modeled flags into `dict`, preserving unrelated entries.
pub(crate) fn write_into(dict: &mut Dictionary, info: &MarkInfo) {
    for (key, value) in [
        ("Marked", info.marked),
        ("Suspects", info.suspects),
        ("UserProperties", info.user_properties),
    ] {
        if value {
            dict.insert(key, Object::Boolean(true));
        } else {
            dict.remove(key.as_bytes());
        }
    }
}

impl Document {
    /// Read the catalog's `/MarkInfo` dictionary (§14.7.1).
    ///
    /// Returns `None` when the catalog has no `/MarkInfo` entry; a
    /// non-dictionary value, a non-boolean flag or more than 4096 entries is
    /// refused.
    pub fn mark_info(&self) -> Result<Option<MarkInfo>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let Some(value) = self.with_object(root, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"MarkInfo").cloned()))
        })?
        else {
            return Ok(None);
        };
        let dict = match self.resolve_shallow(Some(&value))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => return Ok(None),
            _ => return Err(Error::malformed("/MarkInfo must be a dictionary")),
        };
        if dict.entries().len() > MAX_MARK_INFO_ENTRIES {
            return Err(Error::TooMany {
                what: "/MarkInfo entries",
                limit: MAX_MARK_INFO_ENTRIES,
            });
        }
        let flag = |key: &[u8]| -> Result<bool> {
            let Some(value) = dict.get(key) else {
                return Ok(false);
            };
            match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(flag)) => Ok(flag),
                Some(Object::Null) | None => Ok(false),
                _ => Err(Error::malformed("MarkInfo flags must be boolean")),
            }
        };
        Ok(Some(MarkInfo {
            marked: flag(b"Marked")?,
            suspects: flag(b"Suspects")?,
            user_properties: flag(b"UserProperties")?,
        }))
    }
}
