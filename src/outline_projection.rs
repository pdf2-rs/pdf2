//! Single-pass outline projection: items, `/A` actions with `/Next` chains,
//! destination view details and `/C` title colours in one `/First`-/`Next`
//! walk (§12.3.3, §12.3.2.2, §12.6.2, Table 154).

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::ActionBudget;
use crate::action_next::ActionStep;
use crate::destination_detail::{DestinationDetail, DestinationProjection};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::{MAX_OUTLINE_DEPTH, MAX_OUTLINE_NODES};
use crate::object::{Dictionary, Object};

/// One bookmark with its action, destination view detail and title colour,
/// read in a single `/First`-/`Next` walk.
///
/// The same tree shape as [`OutlineItem`](crate::OutlineItem), carrying the
/// fields [`Document::outline_actions_with_next`],
/// [`Document::outline_destinations_detail`] and
/// [`Document::styled_outlines`] report for each item.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineProjectionItem {
    /// The `/Title` string, decoded; empty when the item states none.
    pub title: String,
    /// Whether the item is open in a viewer's default state (positive `/Count`).
    pub open: bool,
    /// Whether the item is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the item is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// The item's destination and exact view parameters, when it carries one.
    pub destination: Option<DestinationDetail>,
    /// The item's `/A` action and `/Next` chain, when it has one.
    pub action: Option<ActionStep>,
    /// The `/C` title colour as RGB components in `0..=1`, when stated.
    pub colour: Option<[f64; 3]>,
    /// This item's children, in document order.
    pub children: Vec<OutlineProjectionItem>,
}

/// First error seen per deferred field category, in traversal order.
#[derive(Default)]
struct WalkErrors {
    action: Option<Error>,
    detail: Option<Error>,
    colour: Option<Error>,
}

impl Document {
    /// Read the bookmark tree with each item's action, destination view and
    /// title colour in one traversal.
    ///
    /// The returned tree has the same structure and order as
    /// [`Document::outlines`]; every item carries the same destination view
    /// [`Document::outline_destinations_detail`] reports, the same `/A`
    /// action and `/Next` chain [`Document::outline_actions_with_next`]
    /// reports, and the same `/C` colour [`Document::styled_outlines`]
    /// reports. Each item's destination is resolved once for both its page
    /// and its view.
    ///
    /// An empty `Vec` when the document carries no outlines. Malformed trees
    /// and nodes past the outline caps are refused as by
    /// [`Document::outlines`]; a `/Next` cycle stops at the repeated item as
    /// there. Errors keep the separate readers' precedence: outline errors
    /// first, then action errors, then destination-view errors, then colour
    /// errors.
    pub fn outline_projection(&self) -> Result<Vec<OutlineProjectionItem>> {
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
        let mut errors = WalkErrors::default();
        let items =
            self.projected_outline_children(&dict, 0, &mut nodes, &mut budget, &mut errors)?;
        if let Some(error) = errors.action.or(errors.detail).or(errors.colour) {
            return Err(error);
        }
        Ok(items)
    }

    fn projected_outline_children(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
        budget: &mut ActionBudget,
        errors: &mut WalkErrors,
    ) -> Result<Vec<OutlineProjectionItem>> {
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
            items.push(self.projected_outline_item(&item, depth, nodes, budget, errors)?);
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

    fn projected_outline_item(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
        budget: &mut ActionBudget,
        errors: &mut WalkErrors,
    ) -> Result<OutlineProjectionItem> {
        let title = match self.resolve_shallow(dict.get(b"Title"))? {
            Some(Object::String(string)) => crate::caps::text(&string)?,
            _ => String::new(),
        };
        let flags = self
            .resolve_shallow(dict.get(b"F"))?
            .and_then(|value| value.as_integer())
            .unwrap_or(0);
        let count = self.resolve_shallow(dict.get(b"Count"))?;
        let open = count.as_ref().and_then(Object::as_integer).unwrap_or(0) > 0;
        let destination = match self.outline_destination_projection(dict)? {
            None => None,
            Some(projection) => match projection.view {
                Ok(view) => {
                    if errors.action.is_none() && errors.detail.is_none() {
                        Some(DestinationDetail {
                            destination: projection.destination,
                            view,
                        })
                    } else {
                        None
                    }
                }
                Err(error) => {
                    if errors.action.is_none() && errors.detail.is_none() {
                        errors.detail = Some(error);
                    }
                    None
                }
            },
        };
        let action = if errors.action.is_some() {
            None
        } else {
            match dict.get(b"A") {
                Some(value) => match self.action_step_entry_budget(value, budget) {
                    Ok(action) => action,
                    Err(error) => {
                        errors.action = Some(error);
                        None
                    }
                },
                None => None,
            }
        };
        let colour =
            if errors.action.is_none() && errors.detail.is_none() && errors.colour.is_none() {
                match crate::outline_colour::outline_colour(self, dict) {
                    Ok(colour) => colour,
                    Err(error) => {
                        errors.colour = Some(error);
                        None
                    }
                }
            } else {
                None
            };
        let children = match dict.get(b"First") {
            Some(_) => self.projected_outline_children(dict, depth + 1, nodes, budget, errors)?,
            None => Vec::new(),
        };
        Ok(OutlineProjectionItem {
            title,
            open,
            bold: flags & 2 != 0,
            italic: flags & 1 != 0,
            destination,
            action,
            colour,
            children,
        })
    }

    /// Resolve an item's destination source once for both its page and view.
    fn outline_destination_projection(
        &self,
        dict: &Dictionary,
    ) -> Result<Option<DestinationProjection>> {
        if let Some(dest) = dict.get(b"Dest") {
            return Ok(Some(self.resolve_destination_projection(dest)?));
        }
        let Some(action) = dict.get(b"A") else {
            return Ok(None);
        };
        let resolved = self.resolve_shallow(Some(action))?;
        let Some(Object::Dictionary(action)) = resolved else {
            return Ok(None);
        };
        let Some(Object::Name(kind)) = self.resolve_shallow(action.get(b"S"))? else {
            return Ok(None);
        };
        if kind.as_slice() != b"GoTo" {
            return Ok(None);
        }
        let Some(dest) = action.get(b"D") else {
            return Ok(None);
        };
        Ok(Some(self.resolve_destination_projection(dest)?))
    }
}
