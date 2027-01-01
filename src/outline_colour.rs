//! Outline item title colour `/C` reading (§12.3.3 Table 154).
//!
//! [`Document::styled_outlines`] walks the same `/Outlines` tree as
//! [`Document::outlines`], in the same order and with the same depth, node and
//! entry bounds, and adds each item's `/C` RGB colour without changing
//! [`OutlineItem`](crate::OutlineItem).

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::{Destination, MAX_OUTLINE_DEPTH, MAX_OUTLINE_NODES};
use crate::object::{Dictionary, Object};

/// One bookmark in the outline tree with its title colour (§12.3.3 Table 154).
///
/// The same tree shape as [`OutlineItem`](crate::OutlineItem), with `/C`
/// exposed as three RGB components. Items without `/C` carry `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledOutlineItem {
    /// The `/Title` string, decoded; empty when the item states none.
    pub title: String,
    /// Whether the item is open in a viewer's default state (positive `/Count`).
    pub open: bool,
    /// Whether the item is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the item is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// Where this bookmark goes, when it carries a destination or action.
    pub destination: Option<Destination>,
    /// The `/C` title colour as RGB components in `0..=1`, when stated.
    pub colour: Option<[f64; 3]>,
    /// This item's children, in document order.
    pub children: Vec<StyledOutlineItem>,
}

/// Refuse a `/C` colour with a non-finite or out-of-range component.
pub(crate) fn validate_colour(colour: [f64; 3]) -> Result<()> {
    for component in colour {
        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
            return Err(Error::malformed(
                "an outline colour component must be finite and in 0..=1",
            ));
        }
    }
    Ok(())
}

pub(crate) fn outline_colour(document: &Document, dict: &Dictionary) -> Result<Option<[f64; 3]>> {
    let Some(value) = dict.get(b"C") else {
        return Ok(None);
    };
    let resolved = document.resolve_shallow(Some(value))?;
    let Some(Object::Array(items)) = resolved else {
        return match resolved {
            None | Some(Object::Null) => Ok(None),
            _ => Err(Error::malformed("an outline /C colour must be an array")),
        };
    };
    if items.len() != 3 {
        return Err(Error::malformed(
            "an outline /C colour must hold three numbers",
        ));
    }
    let mut colour = [0.0; 3];
    for (slot, item) in colour.iter_mut().zip(&items) {
        let resolved = document.resolve_shallow(Some(item))?;
        let component = resolved
            .as_ref()
            .and_then(Object::as_real)
            .ok_or_else(|| Error::malformed("an outline /C colour entry must be a number"))?;
        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
            return Err(Error::malformed(
                "an outline /C colour component must be finite and in 0..=1",
            ));
        }
        *slot = component;
    }
    Ok(Some(colour))
}

impl Document {
    /// The bookmark tree the catalog's `/Outlines` names, with `/C` title
    /// colours (§12.3.3 Table 154), in document order.
    ///
    /// The same structure, order, depth and node bounds as
    /// [`Document::outlines`]; an empty `Vec` when the document carries no
    /// outlines. A `/C` that is not an array of exactly three finite numbers
    /// in `0..=1` is refused. `/C null` reads as `None`.
    pub fn styled_outlines(&self) -> Result<Vec<StyledOutlineItem>> {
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
        self.styled_outline_children(&dict, 0, &mut nodes)
    }

    fn styled_outline_children(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<Vec<StyledOutlineItem>> {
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
            items.push(self.styled_outline_item(&item, depth, nodes)?);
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

    fn styled_outline_item(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<StyledOutlineItem> {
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
        let destination = self.destination_of(dict)?;
        let colour = outline_colour(self, dict)?;
        let children = match dict.get(b"First") {
            Some(_) => self.styled_outline_children(dict, depth + 1, nodes)?,
            None => Vec::new(),
        };
        Ok(StyledOutlineItem {
            title,
            open,
            bold: flags & 2 != 0,
            italic: flags & 1 != 0,
            destination,
            colour,
            children,
        })
    }
}
