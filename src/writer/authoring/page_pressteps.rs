//! Page `/PresSteps` authoring on [`DocumentBuilder`] (§12.4.4.2, Table 163).

use alloc::vec::Vec;

use crate::action_detail_write::action_detail_object;
use crate::error::Result;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_pressteps::{PresentationStepEntry, validate_entries};

use super::DocumentBuilder;
use super::additional_actions::page_target;

impl DocumentBuilder {
    /// Replace page `index`'s `/PresSteps` presentation-step chain
    /// (§12.4.4.2, Table 163).
    ///
    /// Each entry becomes an indirect `/Type /NavNode` dictionary linked with
    /// `/Next` and `/Prev` and pointed to by the page's `/PresSteps` entry.
    /// Durations must be finite and non-negative, actions are serialized
    /// through [`ActionDetail`](crate::ActionDetail) and validated before the
    /// builder changes, and more than
    /// [`PRESSTEPS_MAX_NODES`](crate::PRESSTEPS_MAX_NODES) steps, action
    /// entries past
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// across the chain, an out-of-range page index or an undeclared
    /// optional-content group is refused. An empty slice removes `/PresSteps`
    /// and preserves unrelated page entries.
    pub fn set_presentation_steps(
        &mut self,
        index: usize,
        steps: &[PresentationStepEntry],
    ) -> Result<()> {
        validate_entries(steps)?;
        let _ = page_target(self, index)?;
        let mut actions = Vec::with_capacity(steps.len());
        for step in steps {
            let next = step
                .next_action
                .as_ref()
                .map(|action| {
                    action_detail_object(action, |page| page_target(self, page), |_| false)
                })
                .transpose()?;
            let previous = step
                .previous_action
                .as_ref()
                .map(|action| {
                    action_detail_object(action, |page| page_target(self, page), |_| false)
                })
                .transpose()?;
            actions.push((next, previous));
        }
        if steps.is_empty() {
            self.page_dictionary_mut(index)?.remove(b"PresSteps");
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
        let mut numbers = Vec::with_capacity(nodes.len());
        for node in &nodes {
            numbers.push(self.add_object(Object::Dictionary(node.clone())));
        }
        for (position, node) in nodes.iter_mut().enumerate() {
            if position > 0 {
                node.insert(
                    "Prev",
                    Object::reference(ObjectId::new(numbers[position - 1], 0)),
                );
            }
            if position + 1 < numbers.len() {
                node.insert(
                    "Next",
                    Object::reference(ObjectId::new(numbers[position + 1], 0)),
                );
            }
        }
        for (number, node) in numbers.iter().zip(nodes) {
            self.objects.insert(*number, Object::Dictionary(node));
        }
        let first = ObjectId::new(numbers[0], 0);
        self.page_dictionary_mut(index)?
            .insert("PresSteps", Object::reference(first));
        Ok(())
    }

    /// Remove page `index`'s `/PresSteps` chain, if present.
    ///
    /// Equivalent to calling [`DocumentBuilder::set_presentation_steps`] with
    /// an empty slice; unrelated page entries are preserved.
    pub fn clear_presentation_steps(&mut self, index: usize) -> Result<()> {
        self.set_presentation_steps(index, &[])
    }
}
