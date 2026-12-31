//! Movie actions (§12.6.4.16, Table 202).
//!
//! A `/Movie` action targets a movie annotation and names an operation. It is
//! modelled in a parallel type so existing exhaustive action matches keep
//! compiling.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

/// The `/Operation` names a movie action may carry (§12.6.4.16, Table 202).
pub const MOVIE_OPERATIONS: [&str; 4] = ["Play", "Stop", "Pause", "Resume"];

/// A `/Movie` action (§12.6.4.16, Table 202).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovieAction {
    /// `/Annotation`: the indirect reference to the movie annotation to
    /// manipulate.
    pub annotation: ObjectId,
    /// `/Operation`: the operation to perform; `None` when absent, which the
    /// specification defines as `/Play`.
    pub operation: Option<String>,
}

/// Validate a movie action's `/Operation` name.
pub(crate) fn validate_operation(operation: Option<&str>) -> Result<()> {
    if let Some(operation) = operation
        && !MOVIE_OPERATIONS.contains(&operation)
    {
        return Err(Error::malformed(
            "a /Movie action /Operation is not a standard operation",
        ));
    }
    Ok(())
}

impl Document {
    /// The `/Movie` actions on the page's link annotations, in `/Annots`
    /// order (§12.4, §12.6.4.16 Table 202).
    ///
    /// Every `/Annots` entry contributes one item: `Some` when the entry is a
    /// `/Link` annotation whose `/A` action has `/S /Movie`, and `None` for
    /// every other annotation or link. The `/Annotation` target must be an
    /// indirect reference resolving to a movie annotation dictionary, and
    /// `/Operation`, when present, must be one of [`MOVIE_OPERATIONS`]. A
    /// missing or non-reference `/Annotation`, a non-name `/Operation`, or a
    /// target that does not resolve to a `/Movie` annotation is refused as
    /// malformed.
    pub fn page_annotation_movie_actions(&self, index: usize) -> Result<Vec<Option<MovieAction>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.movie_action_of(entry)?);
        }
        Ok(out)
    }

    fn movie_action_of(&self, entry: &Object) -> Result<Option<MovieAction>> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
            return Ok(None);
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?,
            None => None,
        };
        let Some(Object::Name(name)) = subtype else {
            return Ok(None);
        };
        if name.as_slice() != b"Link" {
            return Ok(None);
        }
        let Some(action_value) = dict.get(b"A") else {
            return Ok(None);
        };
        let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(action_value))? else {
            return Ok(None);
        };
        let kind = match action.get(b"S") {
            Some(value) => self.resolve_shallow(Some(value))?,
            None => None,
        };
        let Some(Object::Name(name)) = kind else {
            return Ok(None);
        };
        if name.as_slice() != b"Movie" {
            return Ok(None);
        }
        if action.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Movie action dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let annotation = match action.get(b"Annotation") {
            Some(Object::Reference(id)) => *id,
            Some(Object::Null) | None => {
                return Err(Error::malformed(
                    "a /Movie action needs an /Annotation reference",
                ));
            }
            Some(_) => {
                return Err(Error::malformed(
                    "a /Movie action /Annotation must be an indirect reference",
                ));
            }
        };
        self.validate_movie_annotation(annotation)?;
        let operation = match action.get(b"Operation") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => None,
                Some(Object::Name(name)) => {
                    let operation = crate::caps::bytes(&name)?;
                    validate_operation(Some(&operation))?;
                    Some(operation)
                }
                Some(_) => {
                    return Err(Error::malformed(
                        "a /Movie action /Operation must be a name",
                    ));
                }
            },
        };
        Ok(Some(MovieAction {
            annotation,
            operation,
        }))
    }

    fn validate_movie_annotation(&self, id: ObjectId) -> Result<()> {
        let object = self
            .get_object(id)
            .map_err(|_| Error::malformed("a /Movie action /Annotation does not resolve"))?;
        let Object::Dictionary(dict) = object else {
            return Err(Error::malformed(
                "a /Movie action /Annotation must resolve to an annotation dictionary",
            ));
        };
        if dict.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Movie annotation dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?,
            None => None,
        };
        match subtype {
            Some(Object::Name(name)) if name.as_slice() == b"Movie" => {}
            Some(_) => {
                return Err(Error::malformed(
                    "a /Movie action /Annotation must be a /Movie annotation",
                ));
            }
            None => return Err(Error::malformed("a /Movie annotation has no /Subtype")),
        }
        if let Some(value) = dict.get(b"Movie") {
            crate::annotation_movie::validate_movie_dictionary_reference(self, value)?;
        }
        Ok(())
    }
}
