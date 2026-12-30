//! Action `/Next` chains (§12.6.2): complete action dictionaries with their
//! optional follow-up actions, bounded in depth, entries and cycles.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::action::Action;
use crate::action_detail::{ActionBudget, ActionDetail};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::{Page, Rect};

/// Most action steps one `/Next` chain may be deep: the root action is depth
/// 1 and every `/Next` adds one, so 16 levels are accepted and 17 refused.
pub const ACTION_NEXT_MAX_DEPTH: usize = 16;
/// Most action steps one `/Next` chain may hold in total, counting the root.
pub const ACTION_NEXT_MAX_ENTRIES: usize = 4096;

/// One action in a `/Next` chain (§12.6.2).
///
/// A dictionary's optional `/Next` entry is one action dictionary or an array
/// of them; both read as `next`, one [`ActionStep`] per dictionary. The owned
/// tree cannot represent a cycle, while readers refuse PDF cycles by object
/// identity, chains deeper than [`ACTION_NEXT_MAX_DEPTH`] and chains with
/// more than [`ACTION_NEXT_MAX_ENTRIES`] steps.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionStep {
    /// The step's own action dictionary, read through [`ActionDetail`].
    pub action: ActionDetail,
    /// Follow-up actions from `/Next`, in document order; empty when absent.
    pub next: Vec<ActionStep>,
}

/// One link annotation with its complete action and `/Next` chain
/// (§12.4, §12.6).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkActionStep {
    /// The annotation's object id, `None` when it sits inline in `/Annots`.
    pub id: Option<ObjectId>,
    /// The link rectangle in page user space.
    pub rect: Rect,
    /// The link's action and its `/Next` chain.
    pub action: ActionStep,
    /// The `/Contents` string, when the annotation carries one.
    pub contents: Option<String>,
}

fn unit_step(action: ActionDetail) -> ActionStep {
    ActionStep {
        action,
        next: Vec::new(),
    }
}

impl Document {
    /// Read the catalog's `/OpenAction` action with its `/Next` chain
    /// (§12.3.2, §12.6.2).
    ///
    /// A destination array, name or string reads as a `/GoTo` step with no
    /// `/Next`; an action dictionary reads through [`ActionDetail`] and its
    /// `/Next` entry. `None` when absent or `null`. Cycles, chains deeper than
    /// [`ACTION_NEXT_MAX_DEPTH`], chains with more than
    /// [`ACTION_NEXT_MAX_ENTRIES`] steps and malformed `/Next` shapes are
    /// refused with [`Error::Malformed`] or [`Error::TooMany`].
    pub fn open_action_with_next(&self) -> Result<Option<ActionStep>> {
        let catalog = self.catalog_dict()?;
        let Some(open) = catalog.get(b"OpenAction") else {
            return Ok(None);
        };
        let resolved;
        let value: &Object = match open {
            Object::Reference(_) => {
                resolved = self.resolve_shallow(Some(open))?.unwrap_or(Object::Null);
                &resolved
            }
            other => other,
        };
        match value {
            Object::Null => Ok(None),
            Object::Array(_) | Object::Name(_) => Ok(Some(unit_step(ActionDetail::Action(
                Action::GoTo(self.resolve_destination(value)?),
            )))),
            Object::Dictionary(_) => self.action_step_entry(open),
            Object::String(name) => {
                let destination = Object::Name(crate::caps::text(name)?.into_bytes());
                Ok(Some(unit_step(ActionDetail::Action(Action::GoTo(
                    self.resolve_destination(&destination)?,
                )))))
            }
            _ => Err(Error::malformed("/OpenAction is not a destination")),
        }
    }

    /// Read the field `name`'s `/A` action with its `/Next` chain (§12.5.2,
    /// §12.6.2).
    ///
    /// Returns `None` when the field carries no `/A` or `/A null`; a missing
    /// field is [`Error::Form`]. Chain bounds and malformed `/Next` shapes are
    /// refused as by [`Document::open_action_with_next`].
    pub fn field_action_with_next(&self, name: &str) -> Result<Option<ActionStep>> {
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
            Some(value) => self.action_step_entry(value),
        }
    }

    /// Every link annotation's action with its `/Next` chain (§12.6.2).
    ///
    /// Same page and annotation order as
    /// [`Document::link_actions_detail`](Self::link_actions_detail); chain
    /// errors are refused as by [`Document::open_action_with_next`]. Retained
    /// steps and fields share the
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// budget across all pages.
    pub fn link_actions_with_next(&self) -> Result<Vec<(usize, LinkActionStep)>> {
        self.with_pages(|pages| {
            let mut links = Vec::with_capacity(pages.len());
            let mut budget = ActionBudget::new();
            for (index, page) in pages.iter().enumerate() {
                crate::annotation_cap::extend_indexed(
                    &mut links,
                    index,
                    self.link_actions_with_next_on_budget(page, &mut budget)?,
                )?;
            }
            Ok(links)
        })?
    }

    /// One page's link annotations with their `/Next` chains (§12.6.2).
    ///
    /// Same entries and order as
    /// [`Document::link_actions_detail_on`](Self::link_actions_detail_on).
    /// Retained steps and fields share the
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// budget across the page's links.
    pub fn link_actions_with_next_on(&self, page: &Page) -> Result<Vec<LinkActionStep>> {
        let mut budget = ActionBudget::new();
        self.link_actions_with_next_on_budget(page, &mut budget)
    }

    fn link_actions_with_next_on_budget(
        &self,
        page: &Page,
        budget: &mut ActionBudget,
    ) -> Result<Vec<LinkActionStep>> {
        let entries = self.annotation_entries(page)?;
        let mut links = Vec::with_capacity(entries.len());
        for entry in &entries {
            let id = match entry {
                Object::Reference(id) => Some(*id),
                _ => None,
            };
            if let Some(link) = self.link_step_of(entry, id, budget)? {
                links.push(link);
            }
        }
        Ok(links)
    }

    fn link_step_of(
        &self,
        value: &Object,
        id: Option<ObjectId>,
        budget: &mut ActionBudget,
    ) -> Result<Option<LinkActionStep>> {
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
            match self.action_step_entry_budget(object, budget)? {
                Some(step) => step,
                None => unit_step(ActionDetail::Action(Action::Other("none"))),
            }
        } else if let Some(dest) = dict.get(b"Dest") {
            let resolved = if matches!(dest, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(dest))?.unwrap_or(Object::Null))
            } else {
                None
            };
            unit_step(ActionDetail::Action(Action::GoTo(
                self.resolve_destination(resolved.as_ref().unwrap_or(dest))?,
            )))
        } else {
            unit_step(ActionDetail::Action(Action::Other("none")))
        };
        let contents = match dict.get(b"Contents") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                _ => None,
            },
            None => None,
        };
        Ok(Some(LinkActionStep {
            id,
            rect,
            action,
            contents,
        }))
    }

    /// Read a `/A` action entry and its `/Next` chain, returning `None` for a
    /// missing or null action.
    pub(crate) fn action_step_entry(&self, value: &Object) -> Result<Option<ActionStep>> {
        let mut budget = ActionBudget::new();
        self.action_step_entry_budget(value, &mut budget)
    }

    pub(crate) fn action_step_entry_budget(
        &self,
        value: &Object,
        budget: &mut ActionBudget,
    ) -> Result<Option<ActionStep>> {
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
                .action_full_detail_budget(Some(object), budget)
                .map(|action| Some(unit_step(action)));
        }
        let mut entries = 0;
        let mut active = BTreeSet::new();
        self.action_step_object(value, 1, &mut entries, &mut active, budget)
            .map(Some)
    }

    fn action_step_object(
        &self,
        value: &Object,
        depth: usize,
        entries: &mut usize,
        active: &mut BTreeSet<ObjectId>,
        budget: &mut ActionBudget,
    ) -> Result<ActionStep> {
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
        let tracked = match value {
            Object::Reference(id) => Some(*id),
            _ => None,
        };
        let Object::Dictionary(dict) = object else {
            return Err(Error::malformed(
                "an action /Next entry is not an action dictionary",
            ));
        };
        let action = self.action_full_detail_budget(Some(object), budget)?;
        let mut next = Vec::new();
        if let Some(next_value) = dict.get(b"Next") {
            self.action_next_steps(next_value, depth, entries, active, budget, &mut next)?;
        }
        if let Some(id) = tracked {
            active.remove(&id);
        }
        Ok(ActionStep { action, next })
    }

    fn action_next_steps(
        &self,
        next: &Object,
        depth: usize,
        entries: &mut usize,
        active: &mut BTreeSet<ObjectId>,
        budget: &mut ActionBudget,
        out: &mut Vec<ActionStep>,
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
                out.push(self.action_step_object(next, depth + 1, entries, active, budget)?);
                Ok(())
            }
            Object::Array(items) => {
                for item in items {
                    out.push(self.action_step_object(item, depth + 1, entries, active, budget)?);
                }
                Ok(())
            }
            _ => Err(Error::malformed(
                "an action /Next is not an action dictionary or array",
            )),
        }
    }
}
