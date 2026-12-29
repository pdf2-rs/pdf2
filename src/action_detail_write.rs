//! Writing [`ActionDetail`] values into action dictionaries (§12.6, §12.7.5).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::{
    ActionDetail, OcgStateChange, RESET_FORM_FLAG_MASK, SUBMIT_FORM_FLAG_MASK,
};
use crate::action_next::{ACTION_NEXT_MAX_DEPTH, ACTION_NEXT_MAX_ENTRIES, ActionStep};
use crate::action_write::{PageTarget, action_object};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

/// Most field names one form action may carry, matching the reader.
pub(crate) const MAX_ACTION_FIELDS: usize = 4096;

fn checked_text(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn checked_non_empty(text: &str, what: &'static str) -> Result<Object> {
    if text.is_empty() {
        return Err(Error::malformed(what));
    }
    checked_text(text)
}

fn field_list(fields: &[String]) -> Result<Object> {
    if fields.len() > MAX_ACTION_FIELDS {
        return Err(Error::TooMany {
            what: "an action's /Fields entries",
            limit: MAX_ACTION_FIELDS,
        });
    }
    let mut items = Vec::with_capacity(fields.len());
    for field in fields {
        items.push(checked_text(field)?);
    }
    Ok(Object::Array(items))
}

fn ocg_state_object<G>(
    changes: &[OcgStateChange],
    preserve_radio_buttons: bool,
    group: G,
) -> Result<Object>
where
    G: Fn(ObjectId) -> bool,
{
    if changes.is_empty() {
        return Err(Error::malformed(
            "a /SetOCGState action needs at least one state change",
        ));
    }
    if changes.len() > MAX_ACTION_FIELDS {
        return Err(Error::TooMany {
            what: "a /SetOCGState action's state changes",
            limit: MAX_ACTION_FIELDS,
        });
    }
    let mut items = Vec::with_capacity(changes.len() + 1);
    let mut current: Option<u8> = None;
    for change in changes {
        let (state, id) = match change {
            OcgStateChange::On(id) => (0_u8, *id),
            OcgStateChange::Off(id) => (1_u8, *id),
            OcgStateChange::Toggle(id) => (2_u8, *id),
        };
        if !group(id) {
            return Err(Error::form(
                "a /SetOCGState action names an undeclared optional content group",
            ));
        }
        if current != Some(state) {
            let name = match state {
                0 => "ON",
                1 => "OFF",
                _ => "Toggle",
            };
            items.push(Object::name(name));
            current = Some(state);
        }
        items.push(Object::Reference(id));
    }
    let mut dict = Dictionary::new();
    dict.insert("S", Object::name("SetOCGState"));
    dict.insert("State", Object::Array(items));
    dict.insert("PreserveRB", Object::Boolean(preserve_radio_buttons));
    Ok(Object::Dictionary(dict))
}

/// Serialize an [`ActionDetail`] into an action dictionary (§12.6, §12.7.5).
///
/// Base actions are written through [`action_object`]; form and
/// `/SetOCGState` actions validate their fields, flags and declared
/// optional-content groups before producing a dictionary.
pub(crate) fn action_detail_object<F, G>(action: &ActionDetail, page: F, group: G) -> Result<Object>
where
    F: Fn(usize) -> Result<PageTarget>,
    G: Fn(ObjectId) -> bool,
{
    let mut dict = Dictionary::new();
    match action {
        ActionDetail::Action(action) => return action_object(action, page),
        ActionDetail::SubmitForm {
            file,
            fields,
            flags,
        } => {
            if flags & !SUBMIT_FORM_FLAG_MASK != 0 {
                return Err(Error::malformed(
                    "a /SubmitForm action has reserved flag bits set",
                ));
            }
            dict.insert("S", Object::name("SubmitForm"));
            dict.insert(
                "F",
                checked_non_empty(file, "a /SubmitForm action needs a URL")?,
            );
            if !fields.is_empty() {
                dict.insert("Fields", field_list(fields)?);
            }
            if *flags != 0 {
                dict.insert("Flags", Object::Integer(i64::from(*flags)));
            }
        }
        ActionDetail::ResetForm { fields, flags } => {
            if flags & !RESET_FORM_FLAG_MASK != 0 {
                return Err(Error::malformed(
                    "a /ResetForm action has reserved flag bits set",
                ));
            }
            dict.insert("S", Object::name("ResetForm"));
            if !fields.is_empty() {
                dict.insert("Fields", field_list(fields)?);
            }
            if *flags != 0 {
                dict.insert("Flags", Object::Integer(i64::from(*flags)));
            }
        }
        ActionDetail::ImportData { file } => {
            dict.insert("S", Object::name("ImportData"));
            dict.insert(
                "F",
                checked_non_empty(file, "an /ImportData action needs a file name")?,
            );
        }
        ActionDetail::SetOcgState {
            changes,
            preserve_radio_buttons,
        } => return ocg_state_object(changes, *preserve_radio_buttons, group),
    }
    Ok(Object::Dictionary(dict))
}

fn step_object<F, G>(
    step: &ActionStep,
    depth: usize,
    entries: &mut usize,
    page: &F,
    group: &G,
) -> Result<Object>
where
    F: Fn(usize) -> Result<PageTarget>,
    G: Fn(ObjectId) -> bool,
{
    if depth > ACTION_NEXT_MAX_DEPTH {
        return Err(Error::malformed(
            "an action /Next chain is nested too deeply",
        ));
    }
    *entries += 1;
    if *entries > ACTION_NEXT_MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "action /Next chain entries",
            limit: ACTION_NEXT_MAX_ENTRIES,
        });
    }
    let mut object = action_detail_object(&step.action, page, group)?;
    if !step.next.is_empty() {
        let mut next = Vec::with_capacity(step.next.len());
        for child in &step.next {
            next.push(step_object(child, depth + 1, entries, page, group)?);
        }
        let value = if next.len() == 1 {
            next.pop().unwrap_or(Object::Null)
        } else {
            Object::Array(next)
        };
        if let Object::Dictionary(dict) = &mut object {
            dict.insert("Next", value);
        }
    }
    Ok(object)
}

/// Serialize an [`ActionStep`] and its `/Next` chain into an action
/// dictionary (§12.6.2).
///
/// A single follow-up action is written as one dictionary and several as an
/// array. Unsupported actions, invalid destinations, reserved form flags,
/// undeclared optional-content groups, chains deeper than
/// [`ACTION_NEXT_MAX_DEPTH`] and chains with more than
/// [`ACTION_NEXT_MAX_ENTRIES`] steps are refused.
pub(crate) fn action_step_object<F, G>(step: &ActionStep, page: F, group: G) -> Result<Object>
where
    F: Fn(usize) -> Result<PageTarget>,
    G: Fn(ObjectId) -> bool,
{
    let mut entries = 0;
    step_object(step, 1, &mut entries, &page, &group)
}
