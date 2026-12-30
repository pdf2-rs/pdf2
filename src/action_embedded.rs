//! Embedded-file `/GoToE` (§12.6.4.4) and document-part `/GoToDp` (§12.6.4.5)
//! action models and readers.
//!
//! These actions live beside [`Action`](crate::Action) and
//! [`ActionDetail`](crate::ActionDetail) in parallel types so existing
//! exhaustive matches keep compiling.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::String;

use crate::action::RemoteDestination;
use crate::action_detail::{ActionBudget, MAX_ACTION_ENTRIES};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most target dictionaries one `/GoToE` `/T` chain may nest: the root target
/// is depth 1 and each nested `/T` adds one, so 16 levels are accepted and 17
/// refused.
pub const GOTO_E_TARGET_MAX_DEPTH: usize = 16;

/// The relationship between the current document and a `/GoToE` target
/// (§12.6.4.4, Table 205 `/R`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoToETargetRelation {
    /// `/P`: the target is the parent of the current document.
    Parent,
    /// `/C`: the target is a child of the current document.
    Child,
}

/// A `/GoToE` target's `/P` page reference (§12.6.4.4, Table 205 `/P`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToETargetPage {
    /// A zero-based page number in the current document.
    Page(usize),
    /// A named destination in the current document.
    Named(String),
}

/// A `/GoToE` target's `/A` annotation reference (§12.6.4.4, Table 205 `/A`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToETargetAnnotation {
    /// A zero-based index in the target page's `/Annots` array.
    Index(usize),
    /// The `/NM` string of the target file attachment annotation.
    Named(String),
}

/// One dictionary in a `/GoToE` action's `/T` target path (§12.6.4.4,
/// Table 205).
///
/// Each target dictionary names one step in the path to the target document;
/// its `/T` entry names the next step. Readers refuse cycles by object
/// identity, chains deeper than [`GOTO_E_TARGET_MAX_DEPTH`] and target
/// dictionaries with more than 4096 entries.
#[derive(Debug, Clone, PartialEq)]
pub struct GoToETarget {
    /// `/R`: whether the target is the current document's parent or child.
    pub relation: GoToETargetRelation,
    /// `/N`: the name in the `/EmbeddedFiles` name tree for a child target.
    pub name: Option<String>,
    /// `/P`: the page or named destination of a file attachment annotation.
    pub page: Option<GoToETargetPage>,
    /// `/A`: the annotation index or `/NM` string for a file attachment
    /// annotation.
    pub annotation: Option<GoToETargetAnnotation>,
    /// `/T`: the nested target dictionary naming the next step in the path.
    pub next: Option<Box<GoToETarget>>,
}

/// A `/GoToE` action jumping into or out of an embedded PDF file
/// (§12.6.4.4, Table 204).
#[derive(Debug, Clone, PartialEq)]
pub struct GoToEAction {
    /// `/F`: the root document of the target relative to the source's root
    /// document, read preferring `/UF` over `/F`; `None` when both share a
    /// root.
    pub file: Option<String>,
    /// `/D`: the destination in the target file, read through the same
    /// page-number, array, name and string forms as `/GoToR`.
    pub destination: RemoteDestination,
    /// `/NewWindow`: whether to open the target document in a new window.
    pub new_window: bool,
    /// `/T`: the first target dictionary of the path; `None` when the target
    /// is in the current document's embedded tree root.
    pub target: Option<GoToETarget>,
}

/// The target of a `/GoToDp` action's `/Dp` entry (§12.6.4.5, Table 206).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToDpTarget {
    /// An indirect reference to a `/DPart` dictionary (the specification's
    /// form).
    Reference(ObjectId),
    /// A text string or name identifying the document part.
    Name(String),
}

/// A `/GoToDp` action changing the view to the start page of a document part
/// (§12.6.4.5, Table 206).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoToDpAction {
    /// `/Dp`: the document part to go to.
    pub target: GoToDpTarget,
}

impl Document {
    pub(crate) fn goto_e_action(
        &self,
        dict: &Dictionary,
        budget: &mut ActionBudget,
    ) -> Result<GoToEAction> {
        let file = match dict.get(b"F") {
            Some(value) => match self.file_spec_name(Some(value))? {
                Some(file) if !file.is_empty() => Some(file),
                Some(_) => {
                    return Err(Error::malformed("a /GoToE action file is empty"));
                }
                None => {
                    return Err(Error::malformed(
                        "a /GoToE action's /F is not a file specification",
                    ));
                }
            },
            None => None,
        };
        let target = match dict.get(b"T") {
            Some(value) => {
                let mut active = BTreeSet::new();
                Some(self.goto_e_target(value, 1, &mut active, budget)?)
            }
            None => None,
        };
        if file.is_none() && target.is_none() {
            return Err(Error::malformed("a /GoToE action needs /F or /T"));
        }
        let destination = self
            .remote_destination(dict.get(b"D"))?
            .ok_or_else(|| Error::malformed("a /GoToE action needs a valid /D destination"))?;
        let new_window = match dict.get(b"NewWindow") {
            None => false,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(Object::Null) | None => false,
                Some(_) => {
                    return Err(Error::malformed(
                        "a /GoToE action's /NewWindow is not a boolean",
                    ));
                }
            },
        };
        Ok(GoToEAction {
            file,
            destination,
            new_window,
            target,
        })
    }

    fn goto_e_target(
        &self,
        value: &Object,
        depth: usize,
        active: &mut BTreeSet<ObjectId>,
        budget: &mut ActionBudget,
    ) -> Result<GoToETarget> {
        if depth > GOTO_E_TARGET_MAX_DEPTH {
            return Err(Error::malformed(
                "a /GoToE target chain is nested too deeply",
            ));
        }
        let resolved;
        let object: &Object = match value {
            Object::Reference(id) => {
                if !active.insert(*id) {
                    return Err(Error::malformed("a /GoToE target chain is cyclic"));
                }
                resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
                &resolved
            }
            other => other,
        };
        let tracked = value.as_reference();
        let Object::Dictionary(dict) = object else {
            return Err(Error::malformed("a /GoToE target is not a dictionary"));
        };
        if dict.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /GoToE target dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        budget.charge(1)?;
        let relation = match dict.get(b"R") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => match name.as_slice() {
                    b"P" => GoToETargetRelation::Parent,
                    b"C" => GoToETargetRelation::Child,
                    _ => {
                        return Err(Error::malformed("a /GoToE target's /R must be /P or /C"));
                    }
                },
                _ => {
                    return Err(Error::malformed("a /GoToE target's /R must be a name"));
                }
            },
            None => return Err(Error::malformed("a /GoToE target needs /R")),
        };
        let name = match dict.get(b"N") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                _ => {
                    return Err(Error::malformed(
                        "a /GoToE target's /N must be a byte string",
                    ));
                }
            },
            None => None,
        };
        let page = match dict.get(b"P") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Integer(page)) => Some(GoToETargetPage::Page(
                    usize::try_from(page)
                        .map_err(|_| Error::malformed("a /GoToE target's /P is negative"))?,
                )),
                Some(Object::String(string)) => {
                    Some(GoToETargetPage::Named(crate::caps::text(&string)?))
                }
                _ => {
                    return Err(Error::malformed(
                        "a /GoToE target's /P must be an integer or byte string",
                    ));
                }
            },
            None => None,
        };
        let annotation = match dict.get(b"A") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Integer(index)) => Some(GoToETargetAnnotation::Index(
                    usize::try_from(index)
                        .map_err(|_| Error::malformed("a /GoToE target's /A is negative"))?,
                )),
                Some(Object::String(string)) => {
                    Some(GoToETargetAnnotation::Named(crate::caps::text(&string)?))
                }
                _ => {
                    return Err(Error::malformed(
                        "a /GoToE target's /A must be an integer or text string",
                    ));
                }
            },
            None => None,
        };
        if relation == GoToETargetRelation::Child
            && name.is_none()
            && (page.is_none() || annotation.is_none())
        {
            return Err(Error::malformed(
                "a /GoToE child target needs /N or both /P and /A",
            ));
        }
        let next = match dict.get(b"T") {
            Some(value) => Some(Box::new(self.goto_e_target(
                value,
                depth + 1,
                active,
                budget,
            )?)),
            None => None,
        };
        if let Some(id) = tracked {
            active.remove(&id);
        }
        Ok(GoToETarget {
            relation,
            name,
            page,
            annotation,
            next,
        })
    }

    pub(crate) fn goto_dp_action(&self, dict: &Dictionary) -> Result<GoToDpAction> {
        let Some(value) = dict.get(b"Dp") else {
            return Err(Error::malformed("a /GoToDp action needs /Dp"));
        };
        let target = match value {
            Object::Reference(id) => match self.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(part)) => {
                    validate_dpart_type(self, &part)?;
                    GoToDpTarget::Reference(*id)
                }
                _ => {
                    return Err(Error::malformed(
                        "a /GoToDp action's /Dp does not resolve to a dictionary",
                    ));
                }
            },
            Object::String(string) => {
                let name = crate::caps::text(string)?;
                if name.is_empty() {
                    return Err(Error::malformed("a /GoToDp action target name is empty"));
                }
                GoToDpTarget::Name(name)
            }
            Object::Name(name) => {
                let name = crate::caps::bytes(name)?;
                if name.is_empty() {
                    return Err(Error::malformed("a /GoToDp action target name is empty"));
                }
                GoToDpTarget::Name(name)
            }
            _ => {
                return Err(Error::malformed(
                    "a /GoToDp action's /Dp must be a reference, string or name",
                ));
            }
        };
        Ok(GoToDpAction { target })
    }
}

/// Require a resolved `/DPart` target to carry `/Type /DPart` (Table 206),
/// resolving `/Type` one level through `source`.
pub(crate) fn validate_dpart_type<S>(source: &S, dict: &Dictionary) -> Result<()>
where
    S: crate::document::ObjectSource + ?Sized,
{
    let Some(value) = dict.get(b"Type") else {
        return Err(Error::malformed(
            "a /GoToDp action's /Dp target needs /Type /DPart",
        ));
    };
    match source.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) if name == b"DPart" => Ok(()),
        Some(Object::Name(_)) => Err(Error::malformed(
            "a /GoToDp action's /Dp target must have /Type /DPart",
        )),
        _ => Err(Error::malformed(
            "a /GoToDp action's /Dp target's /Type must be a name",
        )),
    }
}
