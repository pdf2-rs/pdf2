//! Go-to-3D-view `/GoTo3DView` action model and reader (§12.6.4.16,
//! Table 214/220).
//!
//! The action lives beside [`Action`](crate::Action) and
//! [`ActionDetail`](crate::ActionDetail) in parallel types so existing
//! exhaustive matches keep compiling.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// The keyword names a `/GoTo3DView` action's `/V` may use to select a view
/// relative to the 3D annotation's `/VA` array (§12.6.4.16).
const VIEW_KEYWORDS: [&[u8]; 5] = [b"F", b"L", b"N", b"P", b"D"];

/// The view selected by a `/GoTo3DView` action's `/V` entry (§12.6.4.16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoTo3DViewTarget {
    /// A text string matching a view's `/IN` entry, or one of the keyword
    /// names `/F` (first), `/L` (last), `/N` (next), `/P` (previous) or `/D`
    /// (default).
    Name(String),
    /// A zero-based index into the 3D annotation's `/VA` array.
    Index(i64),
}

/// A `/GoTo3DView` action changing the view of a 3D annotation
/// (§12.6.4.16, Table 214/220).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoTo3DView {
    /// `/TA`: the target 3D annotation, an indirect reference to a
    /// dictionary with `/Subtype /3D`.
    pub annotation: ObjectId,
    /// `/V`: the view to display; `None` when the entry is absent.
    pub view: Option<GoTo3DViewTarget>,
}

impl Document {
    /// The `/GoTo3DView` action of every `/Link` annotation on page `index`,
    /// in `/Annots` order (§12.6.4.16).
    ///
    /// Each entry is `None` when the annotation is not a `/Link` or its `/A`
    /// action is not a `/GoTo3DView` action. A `/TA` that is not an indirect
    /// reference to a `/3D` annotation, a negative `/V` index, an empty or
    /// unbounded `/V` name, a keyword name other than `/F`, `/L`, `/N`, `/P`
    /// or `/D`, and any other `/V` type are refused as malformed.
    pub fn page_annotation_goto3dview_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<GoTo3DView>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let resolved = self.resolve_shallow(Some(entry))?;
            let Some(Object::Dictionary(dict)) = resolved else {
                out.push(None);
                continue;
            };
            if self.annotation_subtype_name(&dict)?.as_deref() != Some(b"Link") {
                out.push(None);
                continue;
            }
            let Some(action) = dict.get(b"A") else {
                out.push(None);
                continue;
            };
            let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(action))? else {
                out.push(None);
                continue;
            };
            let kind = match action.get(b"S") {
                Some(value) => self.resolve_shallow(Some(value))?.unwrap_or(Object::Null),
                None => Object::Null,
            };
            if kind.as_name() != Some(b"GoTo3DView".as_slice()) {
                out.push(None);
                continue;
            }
            out.push(Some(self.goto3dview_action(&action)?));
        }
        Ok(out)
    }

    fn annotation_subtype_name(&self, dict: &Dictionary) -> Result<Option<Vec<u8>>> {
        let Some(value) = dict.get(b"Subtype") else {
            return Ok(None);
        };
        Ok(self
            .resolve_shallow(Some(value))?
            .and_then(|value| value.as_name().map(<[u8]>::to_vec)))
    }

    fn goto3dview_action(&self, dict: &Dictionary) -> Result<GoTo3DView> {
        if dict.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /GoTo3DView action dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let annotation = match dict.get(b"TA") {
            Some(Object::Reference(id)) => *id,
            Some(_) => {
                return Err(Error::malformed(
                    "a /GoTo3DView action's /TA must be an indirect reference",
                ));
            }
            None => {
                return Err(Error::malformed("a /GoTo3DView action needs /TA"));
            }
        };
        let target = self.get_object(annotation)?;
        let target = target.as_dict().ok_or_else(|| {
            Error::malformed("a /GoTo3DView action's /TA does not resolve to a dictionary")
        })?;
        if target.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /GoTo3DView annotation dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        if self.annotation_subtype_name(target)?.as_deref() != Some(b"3D") {
            return Err(Error::malformed(
                "a /GoTo3DView action's /TA must be a /3D annotation",
            ));
        }
        let view = match dict.get(b"V") {
            None => None,
            Some(value) => Some(self.goto3dview_view(value)?),
        };
        Ok(GoTo3DView { annotation, view })
    }

    fn goto3dview_view(&self, value: &Object) -> Result<GoTo3DViewTarget> {
        match self.resolve_shallow(Some(value))? {
            Some(Object::Integer(index)) => {
                if index < 0 {
                    return Err(Error::malformed(
                        "a /GoTo3DView action's /V index is negative",
                    ));
                }
                Ok(GoTo3DViewTarget::Index(index))
            }
            Some(Object::String(string)) => {
                let name = crate::caps::text(&string)?;
                if name.is_empty() {
                    return Err(Error::malformed("a /GoTo3DView action's /V name is empty"));
                }
                Ok(GoTo3DViewTarget::Name(name))
            }
            Some(Object::Name(name)) => {
                if !VIEW_KEYWORDS.contains(&name.as_slice()) {
                    return Err(Error::malformed(
                        "a /GoTo3DView action's /V name must be /F, /L, /N, /P or /D",
                    ));
                }
                Ok(GoTo3DViewTarget::Name(crate::caps::bytes(&name)?))
            }
            _ => Err(Error::malformed(
                "a /GoTo3DView action's /V must be an integer, text string or view keyword",
            )),
        }
    }
}
