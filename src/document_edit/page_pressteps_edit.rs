//! Page `/PresSteps` chain authoring (§12.4.4.2, Table 163).

use alloc::vec::Vec;

use super::additional_actions_edit::action_detail_object_for_edit;
use crate::edit::MutableDocument;
use crate::error::Result;
use crate::object::{Dictionary, Object};
use crate::page_pressteps::{PresentationStepEntry, validate_entries};

impl MutableDocument {
    /// Replace page `page_index`'s `/PresSteps` presentation-step chain
    /// (§12.4.4.2, Table 163).
    ///
    /// Each entry becomes an indirect `/Type /NavNode` dictionary carrying its
    /// `/Dur`, `/NA` and `/PA` entries, linked into a doubly linked list with
    /// `/Next` and `/Prev`; the page's `/PresSteps` entry points at the first
    /// node. Actions are serialized through [`ActionDetail`](crate::ActionDetail)
    /// and validated before anything changes, so an unsupported action, an
    /// out-of-range destination page, a reserved form flag bit, an undeclared
    /// optional-content group, a non-finite or negative duration, an
    /// out-of-range page index, more than
    /// [`PRESSTEPS_MAX_NODES`](crate::PRESSTEPS_MAX_NODES) steps or action
    /// entries past
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// across the chain leaves the overlay unchanged. An empty slice removes `/PresSteps` and preserves
    /// every unrelated page entry.
    pub fn set_presentation_steps(
        &mut self,
        page_index: usize,
        steps: &[PresentationStepEntry],
    ) -> Result<()> {
        self.atomic(|edit| edit.set_presentation_steps_inner(page_index, steps))
    }

    /// Remove page `page_index`'s `/PresSteps` chain, if present.
    ///
    /// Equivalent to calling [`MutableDocument::set_presentation_steps`] with
    /// an empty slice; unrelated page entries are preserved.
    pub fn clear_presentation_steps(&mut self, page_index: usize) -> Result<()> {
        self.set_presentation_steps(page_index, &[])
    }

    fn set_presentation_steps_inner(
        &mut self,
        page_index: usize,
        steps: &[PresentationStepEntry],
    ) -> Result<()> {
        validate_entries(steps)?;
        let mut actions = Vec::with_capacity(steps.len());
        for step in steps {
            let next = step
                .next_action
                .as_ref()
                .map(|action| action_detail_object_for_edit(self, action))
                .transpose()?;
            let previous = step
                .previous_action
                .as_ref()
                .map(|action| action_detail_object_for_edit(self, action))
                .transpose()?;
            actions.push((next, previous));
        }
        let (page_id, mut page_dict) = self.editable_page(page_index)?;
        if steps.is_empty() {
            page_dict.remove(b"PresSteps");
            self.set_object(page_id, Object::Dictionary(page_dict));
            return Ok(());
        }
        let mut nodes = Vec::with_capacity(steps.len());
        for (step, (next_action, previous_action)) in steps.iter().zip(actions) {
            let mut node = Dictionary::new();
            node.insert("Type", Object::name("NavNode"));
            if let Some(seconds) = step.duration {
                node.insert("Dur", Object::Real(seconds));
            }
            if let Some(action) = next_action {
                node.insert("NA", action);
            }
            if let Some(action) = previous_action {
                node.insert("PA", action);
            }
            nodes.push(node);
        }
        let mut ids = Vec::with_capacity(nodes.len());
        for node in &nodes {
            ids.push(self.try_add_object(Object::Dictionary(node.clone()))?);
        }
        for (index, node) in nodes.iter_mut().enumerate() {
            if index > 0 {
                node.insert("Prev", Object::reference(ids[index - 1]));
            }
            if index + 1 < ids.len() {
                node.insert("Next", Object::reference(ids[index + 1]));
            }
        }
        for (id, node) in ids.iter().zip(nodes) {
            self.set_object(*id, Object::Dictionary(node));
        }
        let first = ids[0];
        page_dict.insert("PresSteps", Object::reference(first));
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(())
    }
}
