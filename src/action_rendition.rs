//! `/Rendition` actions (§12.6.4.13, Table 211) and the rendition
//! dictionaries they play (§13.2.3, Table 210).
//!
//! The rendition dictionary's required `/S` names its kind; ISO 32000 defines
//! `/MR` (media rendition) and `/SR` (selector rendition). Other keys such as
//! `/N` and `/MH` are left unmodelled and preserved by authoring.

use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// The largest `/OP` operation value defined by Table 211 (`Resume`).
pub const RENDITION_OPERATION_MAX: i64 = 4;

/// A `/Rendition` action (§12.6.4.13, Table 211).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenditionAction {
    /// `/R`: indirect reference to the rendition dictionary (Table 210) to
    /// play. The dictionary must carry `/S` set to the name `/MR` or `/SR`.
    pub rendition: ObjectId,
    /// `/AN`: indirect reference to the `/Screen` annotation on which the
    /// rendition plays (§12.5.6.18); `None` plays in a floating window.
    pub annotation: Option<ObjectId>,
    /// `/OP`: the operation to perform, in `0..=4` (play, stop, pause,
    /// resume, play-or-resume). `None` when absent; Table 211 defines the
    /// default as `0` (play).
    pub operation: Option<i64>,
}

/// Check that `id` names a rendition dictionary (Table 210): a dictionary
/// with a `/S` name of `/MR` (media rendition) or `/SR` (selector rendition).
pub(crate) fn validate_rendition_dictionary(
    source: &impl ObjectSource,
    id: ObjectId,
) -> Result<()> {
    let object = source.get_object(id)?;
    let Some(dict) = object.as_dict() else {
        return Err(Error::malformed(
            "a rendition action's /R is not a dictionary",
        ));
    };
    if dict.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a rendition dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let kind = match dict.get(b"S") {
        Some(value) => match source.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) => crate::caps::bytes(&name)?,
            _ => {
                return Err(Error::malformed(
                    "a rendition dictionary's /S must be a name",
                ));
            }
        },
        None => return Err(Error::malformed("a rendition dictionary needs /S")),
    };
    if kind != "MR" && kind != "SR" {
        return Err(Error::malformed(
            "a rendition dictionary's /S must be /MR or /SR",
        ));
    }
    Ok(())
}

/// Check that `id` names an annotation dictionary, and that when it states a
/// `/Subtype` the subtype is `/Screen` (§12.5.6.18).
fn validate_screen_annotation(source: &impl ObjectSource, id: ObjectId) -> Result<()> {
    let object = source.get_object(id)?;
    let Some(dict) = object.as_dict() else {
        return Err(Error::malformed(
            "a rendition action's /AN is not an annotation dictionary",
        ));
    };
    if dict.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a rendition action /AN annotation dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let Some(value) = dict.get(b"Subtype") else {
        return Ok(());
    };
    match source.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) => {
            if crate::caps::bytes(&name)?.as_str() == "Screen" {
                Ok(())
            } else {
                Err(Error::malformed(
                    "a rendition action's /AN must be a /Screen annotation",
                ))
            }
        }
        _ => Err(Error::malformed(
            "a rendition action's /AN annotation /Subtype is not a name",
        )),
    }
}

/// Validate every reference and the operation of an authored action before
/// any annotation changes.
pub(crate) fn validate_rendition_action(
    source: &impl ObjectSource,
    action: &RenditionAction,
) -> Result<()> {
    validate_rendition_dictionary(source, action.rendition)?;
    if let Some(annotation) = action.annotation {
        validate_screen_annotation(source, annotation)?;
    }
    if let Some(operation) = action.operation
        && !(0..=RENDITION_OPERATION_MAX).contains(&operation)
    {
        return Err(Error::malformed(
            "a /Rendition action's /OP must be between 0 and 4",
        ));
    }
    Ok(())
}

/// Read a rendition action dictionary already known to be `/S /Rendition`.
pub(crate) fn read_rendition_action(
    source: &impl ObjectSource,
    action: &Dictionary,
) -> Result<RenditionAction> {
    if action.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /Rendition action dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let rendition = match action.get(b"R") {
        Some(Object::Reference(id)) => *id,
        None | Some(Object::Null) => {
            return Err(Error::malformed(
                "a /Rendition action needs an indirect /R rendition reference",
            ));
        }
        Some(_) => {
            return Err(Error::malformed(
                "a /Rendition action's /R must be an indirect reference",
            ));
        }
    };
    validate_rendition_dictionary(source, rendition)?;
    let annotation = match action.get(b"AN") {
        None | Some(Object::Null) => None,
        Some(Object::Reference(id)) => {
            validate_screen_annotation(source, *id)?;
            Some(*id)
        }
        Some(_) => {
            return Err(Error::malformed(
                "a /Rendition action's /AN must be an indirect annotation reference",
            ));
        }
    };
    let operation = match action.get(b"OP") {
        None | Some(Object::Null) => None,
        Some(value) => match source.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => None,
            Some(Object::Integer(value)) => {
                if !(0..=RENDITION_OPERATION_MAX).contains(&value) {
                    return Err(Error::malformed(
                        "a /Rendition action's /OP must be between 0 and 4",
                    ));
                }
                Some(value)
            }
            Some(_) => {
                return Err(Error::malformed(
                    "a /Rendition action's /OP must be an integer",
                ));
            }
        },
    };
    Ok(RenditionAction {
        rendition,
        annotation,
        operation,
    })
}

impl Document {
    /// The `/Rendition` action of each `/Link` annotation on page `index`
    /// (§12.6.4.13, Table 211), aligned with the page's `/Annots` array.
    ///
    /// Entries that are not `/Link` annotations, carry no action, or carry a
    /// different action kind contribute `None`. A `/Link` whose action is
    /// `/S /Rendition` must state an indirect `/R` reference to a rendition
    /// dictionary (a dictionary whose `/S` is `/MR` or `/SR`), may state an
    /// indirect `/AN` reference to a `/Screen` annotation, and may state an
    /// integer `/OP` in `0..=4`; a missing required entry, a wrong type, an
    /// unknown `/S` or an out-of-range `/OP` is refused as malformed, and a
    /// rendition dictionary past 4096 entries as too many.
    pub fn page_annotation_rendition_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<RenditionAction>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.rendition_action_of(entry)?);
        }
        Ok(out)
    }

    fn rendition_action_of(&self, entry: &Object) -> Result<Option<RenditionAction>> {
        let Some(Object::Dictionary(annotation)) = self.resolve_shallow(Some(entry))? else {
            return Ok(None);
        };
        if self.annotation_subtype(&annotation)?.as_deref() != Some("Link") {
            return Ok(None);
        }
        let Some(value) = annotation.get(b"A") else {
            return Ok(None);
        };
        let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(value))? else {
            return Ok(None);
        };
        let kind = match action.get(b"S") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => crate::caps::bytes(&name)?,
                _ => return Ok(None),
            },
            None => return Ok(None),
        };
        if kind != "Rendition" {
            return Ok(None);
        }
        read_rendition_action(self, &action).map(Some)
    }
}
