//! Writing [`ActionDetail`] values into action dictionaries (§12.6, §12.7.5).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action::{
    GoToERelationship, GoToETarget, GoToETargetAnnotation, GoToETargetPage, MAX_GOTOE_TARGET_DEPTH,
};
use crate::action_detail::{
    ActionDetail, OcgStateChange, RESET_FORM_FLAG_MASK, SUBMIT_FORM_FLAG_MASK,
};
use crate::action_write::{PageTarget, action_object, remote_destination};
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

fn target_integer(value: usize, what: &'static str) -> Result<Object> {
    let value = i64::try_from(value).map_err(|_| Error::malformed(what))?;
    Ok(Object::Integer(value))
}

fn goto_e_target_object(target: &GoToETarget, depth: usize) -> Result<Object> {
    if depth >= MAX_GOTOE_TARGET_DEPTH {
        return Err(Error::malformed(
            "a /GoToE action's /T chain is nested too deeply",
        ));
    }
    let mut dict = Dictionary::new();
    match target.relationship {
        GoToERelationship::Parent => {
            if target.name.is_some() || target.page.is_some() || target.annotation.is_some() {
                return Err(Error::malformed(
                    "a parent /GoToE target dictionary takes no /N, /P or /A",
                ));
            }
            dict.insert("R", Object::name("P"));
        }
        GoToERelationship::Child => {
            dict.insert("R", Object::name("C"));
            match (&target.name, &target.page, &target.annotation) {
                (Some(name), None, None) => {
                    dict.insert(
                        "N",
                        checked_non_empty(name, "a /GoToE target name is empty")?,
                    );
                }
                (None, Some(page), Some(annotation)) => {
                    let page = match page {
                        GoToETargetPage::Page(page) => {
                            target_integer(*page, "a /GoToE target page is too large")?
                        }
                        GoToETargetPage::Named(name) => {
                            checked_non_empty(name, "a /GoToE target page name is empty")?
                        }
                    };
                    let annotation = match annotation {
                        GoToETargetAnnotation::Index(index) => {
                            target_integer(*index, "a /GoToE target annotation index is too large")?
                        }
                        GoToETargetAnnotation::Name(name) => {
                            checked_non_empty(name, "a /GoToE target annotation name is empty")?
                        }
                    };
                    dict.insert("P", page);
                    dict.insert("A", annotation);
                }
                _ => {
                    return Err(Error::malformed(
                        "a child /GoToE target needs either /N or both /P and /A",
                    ));
                }
            }
        }
    }
    if let Some(nested) = &target.target {
        dict.insert("T", goto_e_target_object(nested, depth + 1)?);
    }
    Ok(Object::Dictionary(dict))
}

/// Serialize an [`ActionDetail`] into an action dictionary (§12.6, §12.7.5).
///
/// Base actions are written through [`action_object`]; form, `/SetOCGState`,
/// `/GoToE` and `/GoToDp` actions validate their fields, flags, declared
/// optional-content groups, bounded target chains and declared `/DPart`
/// object ids before producing a dictionary.
pub(crate) fn action_detail_object<F, G, P>(
    action: &ActionDetail,
    page: F,
    group: G,
    part: P,
) -> Result<Object>
where
    F: Fn(usize) -> Result<PageTarget>,
    G: Fn(ObjectId) -> bool,
    P: Fn(ObjectId) -> Result<()>,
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
        ActionDetail::GoToE {
            file,
            destination,
            new_window,
            target,
        } => {
            dict.insert("S", Object::name("GoToE"));
            dict.insert(
                "F",
                checked_non_empty(file, "a /GoToE action needs a file name")?,
            );
            dict.insert("D", remote_destination(destination)?);
            if *new_window {
                dict.insert("NewWindow", Object::Boolean(true));
            }
            if let Some(target) = target {
                dict.insert("T", goto_e_target_object(target, 0)?);
            }
        }
        ActionDetail::GoToDp { part: part_id } => {
            part(*part_id)?;
            dict.insert("S", Object::name("GoToDp"));
            dict.insert("Dp", Object::Reference(*part_id));
        }
    }
    Ok(Object::Dictionary(dict))
}
