//! Transition action `/Trans` (§12.6.4.15, Table 219) and its required
//! transition dictionary (§12.4.4, Table 164).
//!
//! The action lives beside [`Action`](crate::Action) and
//! [`ActionDetail`](crate::ActionDetail) in a parallel type so existing
//! exhaustive matches keep compiling.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_props::{PageTransition, TRANSITION_STYLES, read_transition_dictionary};

/// The transition directions defined for `/Trans /Di` (Table 164).
pub const TRANSITION_DIRECTIONS: [i64; 5] = [0, 90, 180, 270, 315];

/// A `/Trans` transition action (§12.6.4.15, Table 219) carrying the required
/// `/Trans` transition dictionary (§12.4.4, Table 164).
///
/// Each optional entry is stored as written; `None` leaves the specification
/// default in force (`R` style, `1` second duration, `H` dimension, `I`
/// motion, `0` direction).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransitionAction {
    /// `/Trans /S`: transition style, default `/R`. One of the standard
    /// transition styles in Table 164.
    pub style: Option<String>,
    /// `/Trans /D`: transition duration in seconds, default `1`. Must be
    /// finite and non-negative.
    pub duration: Option<f64>,
    /// `/Trans /Dm`: dimension, `/H` or `/V`, default `/H`.
    pub dimension: Option<String>,
    /// `/Trans /M`: motion, `/I` or `/O`, default `/I`.
    pub motion: Option<String>,
    /// `/Trans /Di`: direction in degrees (`0`, `90`, `180`, `270`, `315`) or
    /// the name `None` for a `/Fly` transition; default `0`.
    pub direction: Option<String>,
}

impl From<PageTransition> for TransitionAction {
    fn from(transition: PageTransition) -> Self {
        Self {
            style: transition.style,
            duration: transition.duration,
            dimension: transition.dimension,
            motion: transition.motion,
            direction: transition.direction,
        }
    }
}

/// Reject a dictionary that holds the same key twice.
fn reject_duplicate_keys(dict: &Dictionary, what: &'static str) -> Result<()> {
    let entries = dict.entries();
    for (index, (key, _)) in entries.iter().enumerate() {
        if entries[..index].iter().any(|(earlier, _)| earlier == key) {
            return Err(Error::malformed(what));
        }
    }
    Ok(())
}

fn direction_valid(direction: &str) -> bool {
    direction == "None"
        || direction
            .parse::<i64>()
            .is_ok_and(|degrees| TRANSITION_DIRECTIONS.contains(&degrees))
}

/// Validate a `/Trans` transition dictionary's modelled entries before
/// authoring.
pub(crate) fn validate_transition_action(action: &TransitionAction) -> Result<()> {
    if let Some(style) = &action.style {
        crate::caps::check_text(style)?;
        if !TRANSITION_STYLES.contains(&style.as_str()) {
            return Err(Error::malformed("unknown page transition style"));
        }
    }
    if let Some(duration) = action.duration
        && (!duration.is_finite() || duration < 0.0)
    {
        return Err(Error::malformed("page transition /D must be non-negative"));
    }
    if let Some(dimension) = &action.dimension {
        crate::caps::check_text(dimension)?;
        if !matches!(dimension.as_str(), "H" | "V") {
            return Err(Error::malformed("page transition /Dm must be H or V"));
        }
    }
    if let Some(motion) = &action.motion {
        crate::caps::check_text(motion)?;
        if !matches!(motion.as_str(), "I" | "O") {
            return Err(Error::malformed("page transition /M must be I or O"));
        }
    }
    if let Some(direction) = &action.direction {
        crate::caps::check_text(direction)?;
        if !direction_valid(direction) {
            return Err(Error::malformed(
                "page transition /Di must be 0, 90, 180, 270, 315 or None",
            ));
        }
    }
    Ok(())
}

/// Serialize a [`TransitionAction`] into an action dictionary (§12.6.4.15,
/// Table 219).
pub(crate) fn transition_action_object(action: &TransitionAction) -> Result<Object> {
    validate_transition_action(action)?;
    let mut transition = Dictionary::new();
    if let Some(style) = &action.style {
        transition.insert("S", Object::name(style.as_str()));
    }
    if let Some(duration) = action.duration {
        transition.insert("D", Object::Real(duration));
    }
    if let Some(dimension) = &action.dimension {
        transition.insert("Dm", Object::name(dimension.as_str()));
    }
    if let Some(motion) = &action.motion {
        transition.insert("M", Object::name(motion.as_str()));
    }
    if let Some(direction) = &action.direction {
        match direction.as_str() {
            "None" => {
                transition.insert("Di", Object::name("None"));
            }
            degrees => {
                let degrees = degrees
                    .parse::<i64>()
                    .map_err(|_| Error::malformed("page transition /Di is invalid"))?;
                transition.insert("Di", Object::Integer(degrees));
            }
        }
    }
    let mut dict = Dictionary::new();
    dict.insert("S", Object::name("Trans"));
    dict.insert("Trans", Object::Dictionary(transition));
    Ok(Object::Dictionary(dict))
}

/// Whether an action dictionary's `/S` names `/Trans`.
pub(crate) fn is_transition_action<S: ObjectSource + ?Sized>(
    source: &S,
    action: &Dictionary,
) -> Result<bool> {
    let kind = source.resolve_shallow(action.get(b"S"))?;
    Ok(kind.as_ref().and_then(Object::as_name) == Some(b"Trans".as_slice()))
}

/// Read a `/Trans` action dictionary already known to be `/S /Trans`.
pub(crate) fn read_transition_action<S: ObjectSource + ?Sized>(
    source: &S,
    action: &Dictionary,
) -> Result<TransitionAction> {
    if action.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /Trans action dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    reject_duplicate_keys(action, "a /Trans action dictionary has duplicate keys")?;
    let Some(value) = action.get(b"Trans") else {
        return Err(Error::malformed(
            "a /Trans action needs a /Trans dictionary",
        ));
    };
    let Some(Object::Dictionary(transition)) = source.resolve_shallow(Some(value))? else {
        return Err(Error::malformed(
            "a /Trans action's /Trans must be a dictionary",
        ));
    };
    if transition.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /Trans action's transition dictionary entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    reject_duplicate_keys(
        &transition,
        "a /Trans action's transition dictionary has duplicate keys",
    )?;
    // Table 164 entries this model does not expose still reject bad types.
    if let Some(value) = transition.get(b"Type") {
        match source.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => {}
            Some(Object::Name(name)) if name.as_slice() == b"Trans" => {}
            _ => {
                return Err(Error::malformed(
                    "a /Trans transition dictionary /Type must be /Trans",
                ));
            }
        }
    }
    if let Some(value) = transition.get(b"SS") {
        match source.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => {}
            Some(Object::Real(scale)) if scale.is_finite() => {}
            Some(Object::Integer(_)) => {}
            _ => {
                return Err(Error::malformed(
                    "a /Trans transition dictionary /SS must be a finite number",
                ));
            }
        }
    }
    if let Some(value) = transition.get(b"B") {
        match source.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => {}
            Some(Object::Boolean(_)) => {}
            _ => {
                return Err(Error::malformed(
                    "a /Trans transition dictionary /B must be a boolean",
                ));
            }
        }
    }
    let parsed = read_transition_dictionary(source, &transition)?;
    let action = TransitionAction::from(parsed);
    validate_transition_action(&action).map_err(|_| {
        Error::malformed("a /Trans action's transition dictionary has an invalid entry")
    })?;
    Ok(action)
}

impl Document {
    /// The `/Trans` action of every `/Link` annotation on page `index`, aligned
    /// with the page's `/Annots` array (§12.6.4.15, Table 219).
    ///
    /// Entries that are not `/Link` annotations, carry no action, or carry a
    /// different action kind contribute `None`. A `/Link` whose `/A` dictionary
    /// has `/S /Trans` must carry a required `/Trans` transition dictionary
    /// (Table 164): its optional `/S`, `/D`, `/Dm`, `/M` and `/Di` entries are
    /// bounded and checked for valid styles, finite non-negative durations,
    /// dimensions, motions and directions, and duplicate or malformed keys are
    /// refused as malformed.
    pub fn page_annotation_transition_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<TransitionAction>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.transition_action_of(entry)?);
        }
        Ok(out)
    }

    fn transition_action_of(&self, entry: &Object) -> Result<Option<TransitionAction>> {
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
        if !is_transition_action(self, &action)? {
            return Ok(None);
        }
        read_transition_action(self, &action).map(Some)
    }
}
