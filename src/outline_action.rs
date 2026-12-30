//! Outline item `/A` actions in the same tree shape as [`Document::outlines`].

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::action_detail::{ActionBudget, ActionDetail};
use crate::action_next::ActionStep;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::{MAX_OUTLINE_DEPTH, MAX_OUTLINE_NODES};
use crate::object::{Dictionary, Object};

/// One outline item's `/A` action and its children (§12.3.3, §12.6).
///
/// [`Document::outline_actions`] returns the same tree shape as
/// [`Document::outlines`], item for item, so a caller can pair each
/// [`OutlineItem`](crate::OutlineItem) with its action without changing that
/// struct's fields.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineActionNode {
    /// The item's `/A` action, or `None` when it has none.
    pub action: Option<ActionDetail>,
    /// Child items' actions, in document order.
    pub children: Vec<OutlineActionNode>,
}

/// One outline item's `/A` action with its `/Next` chain and its children
/// (§12.3.3, §12.6.2).
///
/// The same tree shape as [`OutlineActionNode`], with each action wrapped in
/// an [`ActionStep`] carrying `/Next`.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineActionStepNode {
    /// The item's `/A` action and `/Next` chain, or `None` when it has none.
    pub action: Option<ActionStep>,
    /// Child items' actions, in document order.
    pub children: Vec<OutlineActionStepNode>,
}

impl Document {
    /// Read every outline item's `/A` action (§12.3.3, §12.6).
    ///
    /// The returned tree has the same structure and order as
    /// [`Document::outlines`]. An empty `Vec` when the document has no
    /// outlines; malformed or cyclic trees and nodes past the outline caps
    /// are refused exactly as by [`Document::outlines`]. Retained action
    /// fields share the
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// budget across the tree.
    pub fn outline_actions(&self) -> Result<Vec<OutlineActionNode>> {
        let catalog = self.catalog_dict()?;
        let Some(outlines) = catalog.get(b"Outlines") else {
            return Ok(Vec::new());
        };
        let root = self
            .resolve_shallow(Some(outlines))?
            .unwrap_or(Object::Null);
        if matches!(root, Object::Null) {
            return Ok(Vec::new());
        }
        let Object::Dictionary(dict) = root else {
            return Err(Error::malformed("catalog /Outlines is not a dictionary"));
        };
        let mut nodes = 0;
        let mut budget = ActionBudget::new();
        self.outline_action_children(&dict, 0, &mut nodes, &mut budget)
    }

    fn outline_action_children(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
        budget: &mut ActionBudget,
    ) -> Result<Vec<OutlineActionNode>> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("the outline tree is nested too deeply"));
        }
        let Some(first) = dict.get(b"First") else {
            return Ok(Vec::new());
        };
        let mut items = Vec::new();
        let mut seen = BTreeSet::new();
        if let Object::Reference(id) = first {
            seen.insert(*id);
        }
        let mut current = self.resolve_shallow(Some(first))?;
        let mut visited = 0;
        while let Some(object) = current.take() {
            visited += 1;
            if visited > self.page_limit() {
                return Err(Error::TooMany {
                    what: "the outline tree",
                    limit: self.page_limit(),
                });
            }
            *nodes += 1;
            if *nodes > MAX_OUTLINE_NODES {
                return Err(Error::TooMany {
                    what: "outline tree nodes",
                    limit: MAX_OUTLINE_NODES,
                });
            }
            let Object::Dictionary(item) = object else {
                return Err(Error::malformed("an outline item is not a dictionary"));
            };
            let next = item.get(b"Next");
            let action = self.action_detail_entry_budget(item.get(b"A"), budget)?;
            let children = match item.get(b"First") {
                Some(_) => self.outline_action_children(&item, depth + 1, nodes, budget)?,
                None => Vec::new(),
            };
            items.push(OutlineActionNode { action, children });
            current = match next {
                Some(reference) => {
                    if let Object::Reference(id) = reference
                        && !seen.insert(*id)
                    {
                        break;
                    }
                    self.resolve_shallow(Some(reference))?
                }
                None => None,
            };
        }
        Ok(items)
    }

    /// Read every outline item's `/A` action with its `/Next` chain
    /// (§12.3.3, §12.6.2).
    ///
    /// The returned tree has the same structure and order as
    /// [`Document::outlines`]. An empty `Vec` when the document has no
    /// outlines; malformed or cyclic trees and nodes past the outline caps
    /// are refused exactly as by [`Document::outlines`], while action chains
    /// are refused as by
    /// [`Document::open_action_with_next`](Self::open_action_with_next).
    pub fn outline_actions_with_next(&self) -> Result<Vec<OutlineActionStepNode>> {
        let catalog = self.catalog_dict()?;
        let Some(outlines) = catalog.get(b"Outlines") else {
            return Ok(Vec::new());
        };
        let root = self
            .resolve_shallow(Some(outlines))?
            .unwrap_or(Object::Null);
        if matches!(root, Object::Null) {
            return Ok(Vec::new());
        }
        let Object::Dictionary(dict) = root else {
            return Err(Error::malformed("catalog /Outlines is not a dictionary"));
        };
        let mut nodes = 0;
        let mut budget = ActionBudget::new();
        self.outline_action_step_children(&dict, 0, &mut nodes, &mut budget)
    }

    fn outline_action_step_children(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
        budget: &mut ActionBudget,
    ) -> Result<Vec<OutlineActionStepNode>> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("the outline tree is nested too deeply"));
        }
        let Some(first) = dict.get(b"First") else {
            return Ok(Vec::new());
        };
        let mut items = Vec::new();
        let mut seen = BTreeSet::new();
        if let Object::Reference(id) = first {
            seen.insert(*id);
        }
        let mut current = self.resolve_shallow(Some(first))?;
        let mut visited = 0;
        while let Some(object) = current.take() {
            visited += 1;
            if visited > self.page_limit() {
                return Err(Error::TooMany {
                    what: "the outline tree",
                    limit: self.page_limit(),
                });
            }
            *nodes += 1;
            if *nodes > MAX_OUTLINE_NODES {
                return Err(Error::TooMany {
                    what: "outline tree nodes",
                    limit: MAX_OUTLINE_NODES,
                });
            }
            let Object::Dictionary(item) = object else {
                return Err(Error::malformed("an outline item is not a dictionary"));
            };
            let next = item.get(b"Next");
            let action = match item.get(b"A") {
                Some(value) => self.action_step_entry_budget(value, budget)?,
                None => None,
            };
            let children = match item.get(b"First") {
                Some(_) => self.outline_action_step_children(&item, depth + 1, nodes, budget)?,
                None => Vec::new(),
            };
            items.push(OutlineActionStepNode { action, children });
            current = match next {
                Some(reference) => {
                    if let Object::Reference(id) = reference
                        && !seen.insert(*id)
                    {
                        break;
                    }
                    self.resolve_shallow(Some(reference))?
                }
                None => None,
            };
        }
        Ok(items)
    }
}
