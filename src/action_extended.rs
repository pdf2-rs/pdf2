//! Extended action reads including `/GoToE` and `/GoToDp` alongside
//! [`ActionDetail`], with optional `/Next` chains (§12.6.2, §12.6.4.4, §12.6.4.5).

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::action::Action;
use crate::action_detail::{ActionBudget, ActionDetail};
use crate::action_embedded::{GoToDpAction, GoToEAction};
use crate::action_next::{ACTION_NEXT_MAX_DEPTH, ACTION_NEXT_MAX_ENTRIES};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::{Page, Rect};

/// A structured action including the embedded-file `/GoToE` and document-part
/// `/GoToDp` actions.
///
/// The exhaustive [`ActionDetail`] enum keeps its original variants for
/// compatibility; these two action kinds are exposed here in parallel.
#[derive(Debug, Clone, PartialEq)]
pub enum ExtendedAction {
    /// Any action already modelled by [`ActionDetail`], including the base
    /// [`Action`] kinds, form actions and `/SetOCGState`.
    Detail(ActionDetail),
    /// A `/GoToE` action jumping into or out of an embedded file (§12.6.4.4).
    GoToE(GoToEAction),
    /// A `/GoToDp` action jumping to a document part (§12.6.4.5).
    GoToDp(GoToDpAction),
}

impl From<ActionDetail> for ExtendedAction {
    fn from(action: ActionDetail) -> Self {
        Self::Detail(action)
    }
}

impl From<Action> for ExtendedAction {
    fn from(action: Action) -> Self {
        Self::Detail(ActionDetail::Action(action))
    }
}

/// One action in an extended `/Next` chain (§12.6.2).
///
/// Like [`ActionStep`](crate::ActionStep), but the step's action may also be a
/// `/GoToE` or `/GoToDp` action. Readers refuse cycles by object identity,
/// chains deeper than [`ACTION_NEXT_MAX_DEPTH`](crate::ACTION_NEXT_MAX_DEPTH)
/// and chains with more than
/// [`ACTION_NEXT_MAX_ENTRIES`](crate::ACTION_NEXT_MAX_ENTRIES) steps.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtendedActionStep {
    /// The step's own action.
    pub action: ExtendedAction,
    /// Follow-up actions from `/Next`, in document order; empty when absent.
    pub next: Vec<ExtendedActionStep>,
}

/// One link annotation with its extended action and `/Next` chain
/// (§12.4, §12.6).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkExtendedActionDetail {
    /// The annotation's object id, `None` when it sits inline in `/Annots`.
    pub id: Option<ObjectId>,
    /// The link rectangle in page user space.
    pub rect: Rect,
    /// The link's extended action and its `/Next` chain.
    pub action: ExtendedActionStep,
    /// The `/Contents` string, when the annotation carries one.
    pub contents: Option<String>,
}

fn unit_step(action: ExtendedAction) -> ExtendedActionStep {
    ExtendedActionStep {
        action,
        next: Vec::new(),
    }
}

impl Document {
    pub(crate) fn action_extended_full_budget(
        &self,
        action: Option<&Object>,
        budget: &mut ActionBudget,
    ) -> Result<ExtendedAction> {
        let Some(Object::Dictionary(dict)) = action else {
            return Ok(ExtendedAction::Detail(ActionDetail::Action(Action::Other(
                "none",
            ))));
        };
        let kind = match dict.get(b"S") {
            Some(value) => self
                .resolve_shallow(Some(value))?
                .and_then(|value| value.as_name().map(<[u8]>::to_vec)),
            None => None,
        };
        match kind.as_deref() {
            Some(name) if name == b"GoToE" => {
                self.goto_e_action(dict, budget).map(ExtendedAction::GoToE)
            }
            Some(name) if name == b"GoToDp" => {
                self.goto_dp_action(dict).map(ExtendedAction::GoToDp)
            }
            _ => self
                .action_full_detail_budget(action, budget)
                .map(ExtendedAction::Detail),
        }
    }

    /// Read the catalog's `/OpenAction` as an [`ExtendedActionStep`]
    /// (§12.3.2, §12.6.2).
    ///
    /// Like [`Document::open_action_with_next`](crate::Document::open_action_with_next),
    /// but also models `/GoToE` and `/GoToDp`. A destination array, name or
    /// string reads as a `/GoTo` step; `None` when absent or `null`. Cycles,
    /// chains deeper than [`ACTION_NEXT_MAX_DEPTH`],
    /// chains over [`ACTION_NEXT_MAX_ENTRIES`]
    /// and malformed action or target shapes are refused.
    pub fn open_action_extended(&self) -> Result<Option<ExtendedActionStep>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        let Some(open) = self.with_object(root, |object| {
            let Object::Dictionary(catalog) = object else {
                return Err(Error::Malformed {
                    what: "catalog /Root is not a dictionary",
                    offset: None,
                });
            };
            Ok(catalog.get(b"OpenAction").cloned())
        })?
        else {
            return Ok(None);
        };
        let resolved;
        let value: &Object = match &open {
            Object::Reference(_) => {
                resolved = self.resolve_shallow(Some(&open))?.unwrap_or(Object::Null);
                &resolved
            }
            other => other,
        };
        match value {
            Object::Null => Ok(None),
            Object::Array(_) | Object::Name(_) => Ok(Some(unit_step(ExtendedAction::Detail(
                ActionDetail::Action(Action::GoTo(self.resolve_destination(value)?)),
            )))),
            Object::Dictionary(_) => self.action_extended_step_entry(&open),
            Object::String(name) => {
                let destination = Object::Name(crate::caps::text(name)?.into_bytes());
                Ok(Some(unit_step(ExtendedAction::Detail(
                    ActionDetail::Action(Action::GoTo(self.resolve_destination(&destination)?)),
                ))))
            }
            _ => Err(Error::malformed("/OpenAction is not a destination")),
        }
    }

    /// Read the field `name`'s `/A` action as an [`ExtendedActionStep`]
    /// (§12.5.2, §12.6.2).
    ///
    /// Like [`Document::field_action_with_next`](crate::Document::field_action_with_next),
    /// but also models `/GoToE` and `/GoToDp`. Returns `None` when the field
    /// carries no `/A` or `/A null`; a missing field is [`Error::Form`].
    pub fn field_action_extended(&self, name: &str) -> Result<Option<ExtendedActionStep>> {
        let field = crate::forms::field(self, name)?
            .ok_or_else(|| Error::form(alloc::format!("no field named `{name}`")))?;
        let Some(id) = crate::forms::field_write_id(&field, None)? else {
            return Ok(None);
        };
        let object = self.get_object(id)?;
        let dict = object
            .as_dict()
            .ok_or_else(|| Error::malformed("the field's object is not a dictionary"))?;
        match dict.get(b"A") {
            None => Ok(None),
            Some(value) => self.action_extended_step_entry(value),
        }
    }

    /// Every link annotation's extended action with its `/Next` chain
    /// (§12.6.2).
    ///
    /// Same page and annotation order as
    /// [`Document::link_actions_with_next`](crate::Document::link_actions_with_next).
    /// Retained steps and fields share the
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// budget across all pages.
    pub fn link_actions_extended(&self) -> Result<Vec<(usize, LinkExtendedActionDetail)>> {
        self.with_pages(|pages| {
            let mut links = Vec::with_capacity(pages.len());
            let mut budget = ActionBudget::new();
            for (index, page) in pages.iter().enumerate() {
                crate::annotation_cap::extend_indexed(
                    &mut links,
                    index,
                    self.link_actions_extended_on_budget(page, &mut budget)?,
                )?;
            }
            Ok(links)
        })?
    }

    /// One page's link annotations with their extended actions and `/Next`
    /// chains (§12.6.2).
    ///
    /// Same entries and order as
    /// [`Document::link_actions_with_next_on`](crate::Document::link_actions_with_next_on).
    pub fn link_actions_extended_on(&self, page: &Page) -> Result<Vec<LinkExtendedActionDetail>> {
        let mut budget = ActionBudget::new();
        self.link_actions_extended_on_budget(page, &mut budget)
    }

    fn link_actions_extended_on_budget(
        &self,
        page: &Page,
        budget: &mut ActionBudget,
    ) -> Result<Vec<LinkExtendedActionDetail>> {
        let entries = self.annotation_entries(page)?;
        let mut links = Vec::with_capacity(entries.len());
        for entry in &entries {
            let id = match entry {
                Object::Reference(id) => Some(*id),
                _ => None,
            };
            if let Some(link) = self.link_extended_of(entry, id, budget)? {
                links.push(link);
            }
        }
        Ok(links)
    }

    fn link_extended_of(
        &self,
        value: &Object,
        id: Option<ObjectId>,
        budget: &mut ActionBudget,
    ) -> Result<Option<LinkExtendedActionDetail>> {
        let resolved = self.resolve_shallow(Some(value))?;
        let Some(Object::Dictionary(dict)) = resolved else {
            return Ok(None);
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?.unwrap_or(Object::Null),
            None => return Ok(None),
        };
        if subtype.as_name() != Some(b"Link".as_slice()) {
            return Ok(None);
        }
        let rect = match dict.get(b"Rect") {
            Some(rect) => crate::navigate::rect_from_array(self, rect)?,
            None => return Ok(None),
        };
        let action = if let Some(object) = dict.get(b"A") {
            match self.action_extended_step_entry_budget(object, budget)? {
                Some(step) => step,
                None => unit_step(ExtendedAction::Detail(ActionDetail::Action(Action::Other(
                    "none",
                )))),
            }
        } else if let Some(dest) = dict.get(b"Dest") {
            let resolved = if matches!(dest, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(dest))?.unwrap_or(Object::Null))
            } else {
                None
            };
            unit_step(ExtendedAction::Detail(ActionDetail::Action(Action::GoTo(
                self.resolve_destination(resolved.as_ref().unwrap_or(dest))?,
            ))))
        } else {
            unit_step(ExtendedAction::Detail(ActionDetail::Action(Action::Other(
                "none",
            ))))
        };
        let contents = match dict.get(b"Contents") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                _ => None,
            },
            None => None,
        };
        Ok(Some(LinkExtendedActionDetail {
            id,
            rect,
            action,
            contents,
        }))
    }

    fn action_extended_step_entry_budget(
        &self,
        value: &Object,
        budget: &mut ActionBudget,
    ) -> Result<Option<ExtendedActionStep>> {
        let resolved;
        let object: &Object = match value {
            Object::Reference(_) => {
                resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
                &resolved
            }
            other => other,
        };
        if matches!(object, Object::Null) {
            return Ok(None);
        }
        if !matches!(object, Object::Dictionary(_)) {
            return self
                .action_extended_full_budget(Some(object), budget)
                .map(|action| Some(unit_step(action)));
        }
        let mut entries = 0;
        let mut active = BTreeSet::new();
        self.action_extended_step_object(value, 1, &mut entries, &mut active, budget)
            .map(Some)
    }

    /// Read a `/A` action entry and its `/Next` chain, returning `None` for a
    /// missing or null action.
    pub(crate) fn action_extended_step_entry(
        &self,
        value: &Object,
    ) -> Result<Option<ExtendedActionStep>> {
        let mut budget = ActionBudget::new();
        self.action_extended_step_entry_budget(value, &mut budget)
    }

    fn action_extended_step_object(
        &self,
        value: &Object,
        depth: usize,
        entries: &mut usize,
        active: &mut BTreeSet<ObjectId>,
        budget: &mut ActionBudget,
    ) -> Result<ExtendedActionStep> {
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
        budget.charge(1)?;
        let resolved;
        let object: &Object = match value {
            Object::Reference(id) => {
                if !active.insert(*id) {
                    return Err(Error::malformed("an action /Next chain is cyclic"));
                }
                resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
                &resolved
            }
            other => other,
        };
        let tracked = value.as_reference();
        let Object::Dictionary(dict) = object else {
            return Err(Error::malformed(
                "an action /Next entry is not an action dictionary",
            ));
        };
        let action = self.action_extended_full_budget(Some(object), budget)?;
        let mut next = Vec::new();
        if let Some(next_value) = dict.get(b"Next") {
            self.action_extended_next_steps(next_value, depth, entries, active, budget, &mut next)?;
        }
        if let Some(id) = tracked {
            active.remove(&id);
        }
        Ok(ExtendedActionStep { action, next })
    }

    fn action_extended_next_steps(
        &self,
        next: &Object,
        depth: usize,
        entries: &mut usize,
        active: &mut BTreeSet<ObjectId>,
        budget: &mut ActionBudget,
        out: &mut Vec<ExtendedActionStep>,
    ) -> Result<()> {
        let resolved;
        let value: &Object = match next {
            Object::Reference(_) => {
                resolved = self.resolve_shallow(Some(next))?.unwrap_or(Object::Null);
                &resolved
            }
            other => other,
        };
        match value {
            Object::Null => Ok(()),
            Object::Dictionary(_) => {
                out.push(self.action_extended_step_object(
                    next,
                    depth + 1,
                    entries,
                    active,
                    budget,
                )?);
                Ok(())
            }
            Object::Array(items) => {
                for item in items {
                    out.push(self.action_extended_step_object(
                        item,
                        depth + 1,
                        entries,
                        active,
                        budget,
                    )?);
                }
                Ok(())
            }
            _ => Err(Error::malformed(
                "an action /Next is not an action dictionary or array",
            )),
        }
    }
}
