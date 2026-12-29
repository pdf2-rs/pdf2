//! Outline item `/C` title colour reading and authoring (§12.3.3, Table 154).

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::ActionDetail;
use crate::document::Document;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::navigate::{Destination, MAX_OUTLINE_DEPTH, MAX_OUTLINE_NODES};
use crate::object::{Dictionary, Object};
use crate::outline_author::{ActionOutlineEntry, Builder, OutlineDestination, write_outline_tree};

/// One bookmark with its `/C` title colour (§12.3.3, Table 154).
///
/// Parallel to [`OutlineItem`](crate::OutlineItem): the same tree fields plus
/// the item's title colour, so the existing outline API is unchanged. `/C` is
/// a three-element DeviceRGB array with finite components in `0..=1`; `None`
/// means the item states no colour, which viewers render as black.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledOutlineEntry {
    /// The `/Title` string, decoded; empty when the item states none.
    pub title: String,
    /// Whether the item is open in a viewer's default state (positive `/Count`).
    pub open: bool,
    /// Whether the item is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the item is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// The `/C` title colour as RGB components in `0..=1`, or `None` when
    /// absent.
    pub colour: Option<[f64; 3]>,
    /// Where this bookmark goes, when it carries a destination or action.
    pub destination: Option<Destination>,
    /// This item's children, in document order.
    pub children: Vec<StyledOutlineEntry>,
}

/// One bookmark written by [`MutableDocument::set_outlines_styled`] and
/// [`DocumentBuilder::set_outlines_styled`](crate::DocumentBuilder::set_outlines_styled)
/// (§12.3.3, Table 154).
///
/// Like [`ActionOutlineEntry`] with a `/C` title colour: `None` writes no
/// `/C` entry (the viewer default is black), while `Some([r, g, b])` writes
/// the three components, each finite and in `0..=1`.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledActionOutlineEntry {
    /// The `/Title` string.
    pub title: String,
    /// Where the bookmark goes; `None` writes no destination.
    pub destination: Option<OutlineDestination>,
    /// A `/A` action instead of a destination (§12.6).
    pub action: Option<ActionDetail>,
    /// Whether the bookmark starts open (positive `/Count`; meaningful with children).
    pub open: bool,
    /// Whether the title is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the title is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// `/C` title colour as RGB components in `0..=1`; `None` omits `/C`.
    pub colour: Option<[f64; 3]>,
    /// Child bookmarks, in document order.
    pub children: Vec<StyledActionOutlineEntry>,
}

/// Validate one authored `/C` colour: three finite components in `0..=1`.
pub(crate) fn validate_outline_colour(colour: [f64; 3]) -> Result<()> {
    for component in colour {
        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
            return Err(Error::malformed(
                "an outline colour component must be a finite number in 0..=1",
            ));
        }
    }
    Ok(())
}

/// Build the `/C` array for an already-validated colour.
pub(crate) fn outline_colour_object(colour: [f64; 3]) -> Object {
    Object::Array(colour.into_iter().map(Object::Real).collect())
}

/// The entry view the outline builder needs, implemented for the existing and
/// styled outline entry types.
pub(crate) trait OutlineEntryLike {
    fn title(&self) -> &str;
    fn destination(&self) -> Option<&OutlineDestination>;
    fn has_action(&self) -> bool;
    fn action(&self, builder: &Builder<'_>) -> Result<Option<Object>>;
    fn open(&self) -> bool;
    fn bold(&self) -> bool;
    fn italic(&self) -> bool;
    fn flags(&self) -> i64 {
        (i64::from(self.bold()) << 1) | i64::from(self.italic())
    }
    fn colour(&self) -> Option<[f64; 3]> {
        None
    }
    fn children(&self) -> &[Self]
    where
        Self: Sized;
}

impl OutlineEntryLike for ActionOutlineEntry {
    fn title(&self) -> &str {
        &self.title
    }
    fn destination(&self) -> Option<&OutlineDestination> {
        self.destination.as_ref()
    }
    fn has_action(&self) -> bool {
        self.action.is_some()
    }
    fn action(&self, builder: &Builder<'_>) -> Result<Option<Object>> {
        self.action
            .as_ref()
            .map(|action| builder.action_object(action))
            .transpose()
    }
    fn open(&self) -> bool {
        self.open
    }
    fn bold(&self) -> bool {
        self.bold
    }
    fn italic(&self) -> bool {
        self.italic
    }
    fn children(&self) -> &[Self] {
        &self.children
    }
}

impl OutlineEntryLike for StyledActionOutlineEntry {
    fn title(&self) -> &str {
        &self.title
    }
    fn destination(&self) -> Option<&OutlineDestination> {
        self.destination.as_ref()
    }
    fn has_action(&self) -> bool {
        self.action.is_some()
    }
    fn action(&self, builder: &Builder<'_>) -> Result<Option<Object>> {
        self.action
            .as_ref()
            .map(|action| builder.action_object(action))
            .transpose()
    }
    fn open(&self) -> bool {
        self.open
    }
    fn bold(&self) -> bool {
        self.bold
    }
    fn italic(&self) -> bool {
        self.italic
    }
    fn colour(&self) -> Option<[f64; 3]> {
        self.colour
    }
    fn children(&self) -> &[Self] {
        &self.children
    }
}

impl Document {
    /// Every outline item's `/C` title colour in depth-first document order.
    ///
    /// Returns an empty vector when the document has no outlines. An item
    /// without `/C`, or with `/C null`, contributes `None` (viewers render
    /// black); malformed `/C` arrays are refused as by
    /// [`Document::outlines_styled`].
    pub fn outline_colours(&self) -> Result<Vec<Option<[f64; 3]>>> {
        fn collect(items: &[StyledOutlineEntry], out: &mut Vec<Option<[f64; 3]>>) {
            for item in items {
                out.push(item.colour);
                collect(&item.children, out);
            }
        }
        let mut out = Vec::new();
        collect(&self.outlines_styled()?, &mut out);
        Ok(out)
    }

    /// The bookmark tree with each item's `/C` title colour (§12.3.3,
    /// Table 154).
    ///
    /// The same tree shape, order and depth/node bounds as
    /// [`Document::outlines`]. A `/C` value must resolve to a three-element
    /// array whose components are finite numbers in `0..=1`; a missing or
    /// null `/C` yields `None`, and any other shape or value is refused as
    /// malformed.
    pub fn outlines_styled(&self) -> Result<Vec<StyledOutlineEntry>> {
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
        self.outline_styled_children(&dict, 0, &mut nodes)
    }

    fn outline_styled_children(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<Vec<StyledOutlineEntry>> {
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
            items.push(self.outline_styled_item(&item, depth, nodes)?);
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

    fn outline_styled_item(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<StyledOutlineEntry> {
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
        let colour = self.outline_colour(dict)?;
        let children = match dict.get(b"First") {
            Some(_) => self.outline_styled_children(dict, depth + 1, nodes)?,
            None => Vec::new(),
        };
        Ok(StyledOutlineEntry {
            title,
            open,
            bold: flags & 2 != 0,
            italic: flags & 1 != 0,
            colour,
            destination,
            children,
        })
    }

    fn outline_colour(&self, dict: &Dictionary) -> Result<Option<[f64; 3]>> {
        let Some(value) = dict.get(b"C") else {
            return Ok(None);
        };
        let resolved = self.resolve_shallow(Some(value))?;
        let Some(Object::Array(items)) = resolved else {
            return match resolved {
                None | Some(Object::Null) => Ok(None),
                _ => Err(Error::malformed("an outline /C colour must be an array")),
            };
        };
        if items.len() != 3 {
            return Err(Error::malformed(
                "an outline /C colour must have exactly three components",
            ));
        }
        let mut colour = [0.0; 3];
        for (slot, item) in colour.iter_mut().zip(items.iter()) {
            let resolved = self.resolve_shallow(Some(item))?;
            let component = resolved
                .as_ref()
                .and_then(Object::as_real)
                .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
                .ok_or_else(|| {
                    Error::malformed(
                        "an outline /C colour component must be a finite number in 0..=1",
                    )
                })?;
            *slot = component;
        }
        Ok(Some(colour))
    }
}

impl MutableDocument {
    /// Replace the catalog's `/Outlines` tree, allowing `/A` actions and `/C`
    /// title colours on items (§12.3.3, Table 154).
    ///
    /// Like [`MutableDocument::set_outlines_with_actions`], but each entry
    /// may also carry a `/C` title colour. A colour must be three finite
    /// components in `0..=1`; `None` writes no `/C` entry. An entry that gives
    /// both a destination and an action is refused, as are an invalid action,
    /// an out-of-range page, an undeclared optional-content group, a title past
    /// the text cap, a tree deeper than the reader accepts and a tree past the
    /// node cap. An empty slice removes `/Outlines`.
    pub fn set_outlines_styled(&mut self, entries: &[StyledActionOutlineEntry]) -> Result<()> {
        write_outline_tree(self, entries)
    }
}
