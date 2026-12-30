//! Writing [`ExtendedAction`] and [`ExtendedActionStep`] values into action
//! dictionaries (§12.6, §12.6.4.4, §12.6.4.5).

use alloc::vec::Vec;

use crate::action_detail_write::action_detail_object;
use crate::action_embedded::{
    GOTO_E_TARGET_MAX_DEPTH, GoToDpAction, GoToDpTarget, GoToEAction, GoToETarget,
    GoToETargetAnnotation, GoToETargetPage, GoToETargetRelation,
};
use crate::action_extended::{ExtendedAction, ExtendedActionStep};
use crate::action_next::{ACTION_NEXT_MAX_DEPTH, ACTION_NEXT_MAX_ENTRIES};
use crate::action_write::{PageTarget, remote_destination};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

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

fn target_object(target: &GoToETarget, depth: usize) -> Result<Object> {
    if depth > GOTO_E_TARGET_MAX_DEPTH {
        return Err(Error::malformed(
            "a /GoToE target chain is nested too deeply",
        ));
    }
    if target.relation == GoToETargetRelation::Child
        && target.name.is_none()
        && (target.page.is_none() || target.annotation.is_none())
    {
        return Err(Error::malformed(
            "a /GoToE child target needs /N or both /P and /A",
        ));
    }
    let mut dict = Dictionary::new();
    dict.insert(
        "R",
        Object::name(match target.relation {
            GoToETargetRelation::Parent => "P",
            GoToETargetRelation::Child => "C",
        }),
    );
    if let Some(name) = &target.name {
        dict.insert("N", checked_text(name)?);
    }
    if let Some(page) = &target.page {
        let value = match page {
            GoToETargetPage::Page(index) => {
                let index = i64::try_from(*index)
                    .map_err(|_| Error::malformed("a /GoToE target page is too large"))?;
                Object::Integer(index)
            }
            GoToETargetPage::Named(name) => checked_text(name)?,
        };
        dict.insert("P", value);
    }
    if let Some(annotation) = &target.annotation {
        let value = match annotation {
            GoToETargetAnnotation::Index(index) => {
                let index = i64::try_from(*index)
                    .map_err(|_| Error::malformed("a /GoToE target annotation is too large"))?;
                Object::Integer(index)
            }
            GoToETargetAnnotation::Named(name) => checked_text(name)?,
        };
        dict.insert("A", value);
    }
    if let Some(next) = &target.next {
        dict.insert("T", target_object(next, depth + 1)?);
    }
    Ok(Object::Dictionary(dict))
}

fn goto_e_object(action: &GoToEAction) -> Result<Object> {
    if action.file.is_none() && action.target.is_none() {
        return Err(Error::malformed("a /GoToE action needs /F or /T"));
    }
    let mut dict = Dictionary::new();
    dict.insert("S", Object::name("GoToE"));
    if let Some(file) = &action.file {
        dict.insert(
            "F",
            checked_non_empty(file, "a /GoToE action file is empty")?,
        );
    }
    dict.insert("D", remote_destination(&action.destination)?);
    if action.new_window {
        dict.insert("NewWindow", Object::Boolean(true));
    }
    if let Some(target) = &action.target {
        dict.insert("T", target_object(target, 1)?);
    }
    Ok(Object::Dictionary(dict))
}

fn goto_dp_object(action: &GoToDpAction) -> Result<Object> {
    let mut dict = Dictionary::new();
    dict.insert("S", Object::name("GoToDp"));
    match &action.target {
        GoToDpTarget::Reference(id) => {
            dict.insert("Dp", Object::Reference(*id));
        }
        GoToDpTarget::Name(name) => {
            dict.insert(
                "Dp",
                checked_non_empty(name, "a /GoToDp action target name is empty")?,
            );
        }
    }
    Ok(Object::Dictionary(dict))
}

/// Serialize an [`ExtendedAction`] into an action dictionary (§12.6).
///
/// Actions already modelled by [`ActionDetail`] serialize through
/// [`action_detail_object`]; `/GoToE` and `/GoToDp` validate their required
/// entries, target chains and relations before producing a dictionary.
pub(crate) fn action_extended_object<F, G>(
    action: &ExtendedAction,
    page: F,
    group: G,
) -> Result<Object>
where
    F: Fn(usize) -> Result<PageTarget>,
    G: Fn(ObjectId) -> bool,
{
    match action {
        ExtendedAction::Detail(detail) => action_detail_object(detail, page, group),
        ExtendedAction::GoToE(action) => goto_e_object(action),
        ExtendedAction::GoToDp(action) => goto_dp_object(action),
    }
}

fn step_object<F, G>(
    step: &ExtendedActionStep,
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
    let mut object = action_extended_object(&step.action, page, group)?;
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

/// Serialize an [`ExtendedActionStep`] and its `/Next` chain into an action
/// dictionary (§12.6.2).
///
/// A single follow-up action is written as one dictionary and several as an
/// array. Unsupported actions, invalid destinations or target shapes, reserved
/// form flags, undeclared optional-content groups, chains deeper than
/// [`ACTION_NEXT_MAX_DEPTH`] and chains with more than
/// [`ACTION_NEXT_MAX_ENTRIES`] steps are refused.
pub(crate) fn action_extended_step_object<F, G>(
    step: &ExtendedActionStep,
    page: F,
    group: G,
) -> Result<Object>
where
    F: Fn(usize) -> Result<PageTarget>,
    G: Fn(ObjectId) -> bool,
{
    let mut entries = 0;
    step_object(step, 1, &mut entries, &page, &group)
}
