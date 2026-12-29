//! Reading `/GoToE` and `/GoToDp` action dictionaries (§12.6.4.4, §12.6.4.5).

use alloc::boxed::Box;
use alloc::collections::BTreeSet;

use crate::action::{
    Action, GoToERelationship, GoToETarget, GoToETargetAnnotation, GoToETargetPage,
    MAX_GOTOE_TARGET_DEPTH,
};
use crate::action_detail::{ActionDetail, MAX_ACTION_ENTRIES};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

enum TargetRead {
    Absent,
    Present(GoToETarget),
    Malformed,
}

fn fallback(reason: &'static str) -> ActionDetail {
    ActionDetail::Action(Action::Other(reason))
}

impl Document {
    pub(crate) fn goto_e_action(&self, dict: &Dictionary) -> Result<ActionDetail> {
        let Some(file) = self.file_spec_name(dict.get(b"F"))? else {
            return Ok(fallback("gotoe"));
        };
        if file.is_empty() {
            return Ok(fallback("gotoe"));
        }
        let Some(destination) = self.remote_destination(dict.get(b"D"))? else {
            return Ok(fallback("gotoe"));
        };
        let new_window = match dict.get(b"NewWindow") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(Object::Null) | None => false,
                Some(_) => return Ok(fallback("gotoe")),
            },
            None => false,
        };
        let target = match dict.get(b"T") {
            None => None,
            Some(value) => {
                let mut seen = BTreeSet::new();
                match self.goto_e_target(value, 0, &mut seen)? {
                    TargetRead::Absent => None,
                    TargetRead::Present(target) => Some(target),
                    TargetRead::Malformed => return Ok(fallback("gotoe")),
                }
            }
        };
        Ok(ActionDetail::GoToE {
            file,
            destination,
            new_window,
            target,
        })
    }

    pub(crate) fn goto_dp_action(&self, dict: &Dictionary) -> Result<ActionDetail> {
        let Some(value) = dict.get(b"Dp") else {
            return Ok(fallback("gotodp"));
        };
        let Object::Reference(part) = value else {
            return Ok(fallback("gotodp"));
        };
        let part = *part;
        let Ok(object) = self.get_object(part) else {
            return Ok(fallback("gotodp"));
        };
        let Some(part_dict) = object.as_dict() else {
            return Ok(fallback("gotodp"));
        };
        let ty = self.resolve_shallow(part_dict.get(b"Type"))?;
        if ty.as_ref().and_then(Object::as_name) != Some(b"DPart".as_slice()) {
            return Ok(fallback("gotodp"));
        }
        let declared = self
            .document_parts()?
            .iter()
            .any(|entry| entry.id == Some(part));
        if !declared {
            return Ok(fallback("gotodp"));
        }
        Ok(ActionDetail::GoToDp { part })
    }

    fn goto_e_target(
        &self,
        value: &Object,
        depth: usize,
        seen: &mut BTreeSet<ObjectId>,
    ) -> Result<TargetRead> {
        if depth >= MAX_GOTOE_TARGET_DEPTH {
            return Err(Error::TooMany {
                what: "a /GoToE action's /T chain",
                limit: MAX_GOTOE_TARGET_DEPTH,
            });
        }
        if let Object::Reference(id) = value
            && !seen.insert(*id)
        {
            return Err(Error::malformed("a /GoToE action's /T chain is cyclic"));
        }
        let resolved = self.resolve_shallow(Some(value))?;
        let Some(Object::Dictionary(dict)) = resolved else {
            return Ok(match resolved {
                None | Some(Object::Null) => TargetRead::Absent,
                Some(_) => TargetRead::Malformed,
            });
        };
        if dict.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /GoToE target dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let relationship = match self.resolve_shallow(dict.get(b"R"))? {
            Some(Object::Name(name)) => match name.as_slice() {
                b"P" => GoToERelationship::Parent,
                b"C" => GoToERelationship::Child,
                _ => return Ok(TargetRead::Malformed),
            },
            Some(Object::Null) | None => return Ok(TargetRead::Malformed),
            Some(_) => return Ok(TargetRead::Malformed),
        };
        let name = match self.resolve_shallow(dict.get(b"N"))? {
            Some(Object::String(string)) => Some(crate::caps::text(&string)?),
            Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
            Some(Object::Null) | None => None,
            Some(_) => return Ok(TargetRead::Malformed),
        };
        let page = match self.resolve_shallow(dict.get(b"P"))? {
            Some(Object::Integer(page)) => match usize::try_from(page) {
                Ok(page) => Some(GoToETargetPage::Page(page)),
                Err(_) => return Ok(TargetRead::Malformed),
            },
            Some(Object::String(string)) => {
                Some(GoToETargetPage::Named(crate::caps::text(&string)?))
            }
            Some(Object::Name(name)) => Some(GoToETargetPage::Named(crate::caps::bytes(&name)?)),
            Some(Object::Null) | None => None,
            Some(_) => return Ok(TargetRead::Malformed),
        };
        let annotation = match self.resolve_shallow(dict.get(b"A"))? {
            Some(Object::Integer(index)) => match usize::try_from(index) {
                Ok(index) => Some(GoToETargetAnnotation::Index(index)),
                Err(_) => return Ok(TargetRead::Malformed),
            },
            Some(Object::String(string)) => {
                Some(GoToETargetAnnotation::Name(crate::caps::text(&string)?))
            }
            Some(Object::Null) | None => None,
            Some(_) => return Ok(TargetRead::Malformed),
        };
        let consistent = match relationship {
            GoToERelationship::Parent => name.is_none() && page.is_none() && annotation.is_none(),
            GoToERelationship::Child => {
                (name.is_some() && page.is_none() && annotation.is_none())
                    || (name.is_none() && page.is_some() && annotation.is_some())
            }
        };
        if !consistent {
            return Ok(TargetRead::Malformed);
        }
        let nested = match dict.get(b"T") {
            None => None,
            Some(value) => match self.goto_e_target(value, depth + 1, seen)? {
                TargetRead::Absent => None,
                TargetRead::Present(target) => Some(Box::new(target)),
                TargetRead::Malformed => return Ok(TargetRead::Malformed),
            },
        };
        Ok(TargetRead::Present(GoToETarget {
            relationship,
            name,
            page,
            annotation,
            target: nested,
        }))
    }
}
