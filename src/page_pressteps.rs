//! Page `/PresSteps` sub-page navigation chains (§12.4.4.2, Table 163).
//!
//! A page's `/PresSteps` entry points at the first of a doubly linked list of
//! `/NavNode` dictionaries. Each node carries the forward (`/NA`) and backward
//! (`/PA`) actions and the automatic-advance duration (`/Dur`), while `/Next`
//! and `/Prev` link the nodes in order.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::action::Action;
use crate::action_detail::{ActionBudget, ActionDetail};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most nodes one `/PresSteps` chain may hold.
pub const PRESSTEPS_MAX_NODES: usize = 65_536;

/// Most entries one navigation node dictionary may hold.
pub(crate) const MAX_NAV_NODE_ENTRIES: usize = 4096;

/// One node of a page's `/PresSteps` sub-page navigation chain
/// (§12.4.4.2, Table 163).
#[derive(Debug, Clone, PartialEq)]
pub struct PresentationStep {
    /// The node's indirect object id, `None` when the node is direct.
    pub id: Option<ObjectId>,
    /// `/Dur`: seconds before auto-advancing to the next step, when present.
    pub duration: Option<f64>,
    /// `/NA`: the action executed when moving forward to this step.
    pub next_action: Option<ActionDetail>,
    /// `/PA`: the action executed when moving backward to this step.
    pub previous_action: Option<ActionDetail>,
}

/// A page's complete `/PresSteps` chain in `/Next` order (§12.4.4.2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresentationSteps {
    /// The first node's object id, `None` when absent or direct.
    pub first: Option<ObjectId>,
    /// Steps in `/Next` order; empty when the page has no `/PresSteps`.
    pub steps: Vec<PresentationStep>,
}

/// One step passed to
/// [`MutableDocument::set_presentation_steps`](crate::MutableDocument::set_presentation_steps)
/// or
/// [`DocumentBuilder::set_presentation_steps`](crate::DocumentBuilder::set_presentation_steps).
///
/// All three fields are optional: a step may carry only a duration, only one
/// or both actions, or nothing at all (for example to pause on a canvas).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresentationStepEntry {
    /// `/Dur`: seconds before auto-advancing to the next step.
    pub duration: Option<f64>,
    /// `/NA`: the action executed when moving forward to this step.
    pub next_action: Option<ActionDetail>,
    /// `/PA`: the action executed when moving backward to this step.
    pub previous_action: Option<ActionDetail>,
}

fn page_dictionary(document: &Document, index: usize) -> Result<Option<Dictionary>> {
    document.with_page(index, |page| {
        let Some(id) = page.id else {
            return Ok(None);
        };
        let object = document.get_object(id)?;
        match object {
            Object::Dictionary(dict) => Ok(Some(dict)),
            _ => Err(Error::malformed("the page object is not a dictionary")),
        }
    })
}

fn check_node_type(document: &Document, dict: &Dictionary) -> Result<()> {
    let Some(value) = dict.get(b"Type") else {
        return Ok(());
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) if name.as_slice() == b"NavNode" => Ok(()),
        Some(Object::Null) | None => Ok(()),
        _ => Err(Error::malformed("a /PresSteps node /Type must be /NavNode")),
    }
}

fn node_duration(document: &Document, dict: &Dictionary) -> Result<Option<f64>> {
    let Some(value) = dict.get(b"Dur") else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Integer(value)) if value >= 0 => Ok(Some(value as f64)),
        Some(Object::Real(value)) if value.is_finite() && value >= 0.0 => Ok(Some(value)),
        Some(Object::Integer(_)) | Some(Object::Real(_)) => Err(Error::malformed(
            "a /PresSteps node /Dur must be finite and non-negative",
        )),
        Some(Object::Null) | None => Ok(None),
        _ => Err(Error::malformed("a /PresSteps node /Dur must be a number")),
    }
}

fn node_action(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    budget: &mut ActionBudget,
) -> Result<Option<ActionDetail>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let resolved = match document.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => return Ok(None),
        Some(Object::Dictionary(dict)) => Object::Dictionary(dict),
        _ => {
            return Err(Error::malformed(
                "a /PresSteps node action must be an action dictionary",
            ));
        }
    };
    match document.action_detail_entry_budget(Some(&resolved), budget)? {
        Some(ActionDetail::Action(Action::Other("none"))) | None => Ok(None),
        action => Ok(action),
    }
}

fn check_previous_link(
    document: &Document,
    dict: &Dictionary,
    previous_id: Option<ObjectId>,
    previous: Option<&Dictionary>,
) -> Result<()> {
    let Some(value) = dict.get(b"Prev") else {
        return Ok(());
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => Ok(()),
        Some(Object::Dictionary(prev)) => {
            let matches = match value {
                Object::Reference(id) => previous_id == Some(*id),
                Object::Dictionary(_) => previous.is_some_and(|node| node == &prev),
                _ => false,
            };
            if !matches {
                return Err(Error::malformed(
                    "a /PresSteps node /Prev does not match the previous node",
                ));
            }
            Ok(())
        }
        Some(_) => Err(Error::malformed(
            "/PresSteps /Prev must be a navigation node dictionary",
        )),
    }
}

/// Validate one navigation node and read its modeled fields.
fn read_node(
    document: &Document,
    dict: &Dictionary,
    id: Option<ObjectId>,
    previous_id: Option<ObjectId>,
    previous: Option<&Dictionary>,
    budget: &mut ActionBudget,
) -> Result<PresentationStep> {
    if dict.entries().len() > MAX_NAV_NODE_ENTRIES {
        return Err(Error::TooMany {
            what: "a /PresSteps node dictionary's entries",
            limit: MAX_NAV_NODE_ENTRIES,
        });
    }
    check_node_type(document, dict)?;
    check_previous_link(document, dict, previous_id, previous)?;
    Ok(PresentationStep {
        id,
        duration: node_duration(document, dict)?,
        next_action: node_action(document, dict, b"NA", budget)?,
        previous_action: node_action(document, dict, b"PA", budget)?,
    })
}

impl Document {
    /// Read page `page_index`'s `/PresSteps` presentation-step chain
    /// (§12.4.4.2, Table 163).
    ///
    /// Returns an empty vector when the page has no `/PresSteps` entry. The
    /// chain is followed through `/Next` from the first node. Each node must
    /// be a `/NavNode` dictionary (when `/Type` is present), `/Dur` when
    /// present must be finite and non-negative, `/NA` and `/PA` must be action
    /// dictionaries read through [`ActionDetail`] and `/Prev` when present
    /// must point back at the immediately preceding node (by reference id or,
    /// for direct nodes, as an equal dictionary), with no `/Prev` on the
    /// first node. Malformed node
    /// shapes, wrong `/Type` names, invalid durations, malformed actions,
    /// repeated node ids (cycles), mismatched `/Prev` links and chains longer
    /// than [`PRESSTEPS_MAX_NODES`] are refused, as are action fields past
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES).
    pub fn presentation_steps(&self, page_index: usize) -> Result<Vec<PresentationStep>> {
        Ok(self.presentation_steps_chain(page_index)?.steps)
    }

    /// Read page `page_index`'s complete `/PresSteps` chain including its
    /// first node's object id (§12.4.4.2).
    ///
    /// Same refusals as [`Document::presentation_steps`]; an absent
    /// `/PresSteps` returns an empty [`PresentationSteps`] with no first node.
    pub fn presentation_steps_chain(&self, page_index: usize) -> Result<PresentationSteps> {
        let Some(page_dict) = page_dictionary(self, page_index)? else {
            return Ok(PresentationSteps::default());
        };
        let Some(value) = page_dict.get(b"PresSteps") else {
            return Ok(PresentationSteps::default());
        };
        let (first, mut dict) = match value {
            Object::Reference(id) => match self.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(dict)) => (Some(*id), dict),
                Some(Object::Null) | None => return Ok(PresentationSteps::default()),
                _ => {
                    return Err(Error::malformed(
                        "/PresSteps must be a navigation node dictionary",
                    ));
                }
            },
            Object::Dictionary(dict) => (None, dict.clone()),
            Object::Null => return Ok(PresentationSteps::default()),
            _ => {
                return Err(Error::malformed(
                    "/PresSteps must be a navigation node dictionary",
                ));
            }
        };
        let mut budget = ActionBudget::new();
        let mut seen = BTreeSet::new();
        if let Some(id) = first {
            seen.insert(id);
        }
        let mut steps = Vec::new();
        let mut previous_id = None;
        let mut previous_dict: Option<Dictionary> = None;
        let mut node_id = first;
        loop {
            if steps.len() >= PRESSTEPS_MAX_NODES {
                return Err(Error::TooMany {
                    what: "a /PresSteps chain",
                    limit: PRESSTEPS_MAX_NODES,
                });
            }
            steps.push(read_node(
                self,
                &dict,
                node_id,
                previous_id,
                previous_dict.as_ref(),
                &mut budget,
            )?);
            let next = match dict.get(b"Next") {
                None => None,
                Some(next_value) => match self.resolve_shallow(Some(next_value))? {
                    Some(Object::Null) | None => None,
                    Some(Object::Dictionary(next_dict)) => {
                        let next_id = match next_value {
                            Object::Reference(id) => Some(*id),
                            _ => None,
                        };
                        if let Some(id) = next_id
                            && !seen.insert(id)
                        {
                            return Err(Error::malformed("a /PresSteps chain repeats a node"));
                        }
                        Some((next_id, next_dict))
                    }
                    _ => {
                        return Err(Error::malformed(
                            "/PresSteps /Next must be a navigation node dictionary",
                        ));
                    }
                },
            };
            previous_id = node_id;
            previous_dict = Some(dict);
            let Some((next_id, next_dict)) = next else {
                break;
            };
            node_id = next_id;
            dict = next_dict;
        }
        Ok(PresentationSteps { first, steps })
    }
}

/// Validate authored steps before anything is serialized or mutated.
///
/// Actions share one [`ActionBudget`] across the whole chain, matching the
/// entries [`Document::presentation_steps`] retains when reading it back.
pub(crate) fn validate_entries(steps: &[PresentationStepEntry]) -> Result<()> {
    if steps.len() > PRESSTEPS_MAX_NODES {
        return Err(Error::TooMany {
            what: "a /PresSteps chain",
            limit: PRESSTEPS_MAX_NODES,
        });
    }
    let mut budget = ActionBudget::new();
    for step in steps {
        if let Some(seconds) = step.duration
            && (!seconds.is_finite() || seconds < 0.0)
        {
            return Err(Error::malformed(
                "a /PresSteps step /Dur must be finite and non-negative",
            ));
        }
        if let Some(action) = &step.next_action {
            budget.charge_action_detail(action)?;
        }
        if let Some(action) = &step.previous_action {
            budget.charge_action_detail(action)?;
        }
    }
    Ok(())
}
