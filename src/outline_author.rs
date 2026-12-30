//! Authoring document outlines through [`MutableDocument`] (§12.3.3).

use crate::action_detail::ActionDetail;
use crate::action_detail_write::{action_detail_object, action_step_object};
use crate::action_next::ActionStep;
use crate::action_write::PageTarget;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::navigate::{MAX_OUTLINE_DEPTH, MAX_OUTLINE_NODES};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::outline_colour::validate_colour;
use crate::outline_entry::OutlineEntryLike;
use crate::page::Rect;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// How an authored destination displays its page (§12.3.2, §12.3.3).
#[derive(Debug, Clone, PartialEq)]
pub enum DestinationView {
    /// `/Fit` — fit the page inside the window.
    Fit,
    /// `/FitH` — fit the page width, optionally at a top edge.
    FitHorizontally(Option<f64>),
    /// `/FitV` — fit the page height, optionally at a left edge.
    FitVertically(Option<f64>),
    /// `/FitR` — fit `[left bottom right top]` inside the window.
    FitRectangle([f64; 4]),
    /// `/XYZ` — show a point at a zoom; `None` leaves the value unchanged.
    Xyz {
        /// Left coordinate, or `None` for the current position.
        left: Option<f64>,
        /// Top coordinate, or `None` for the current position.
        top: Option<f64>,
        /// Zoom factor, or `None` for the current zoom.
        zoom: Option<f64>,
    },
}

/// A destination authored on an outline item (§12.3.2).
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineDestination {
    /// Zero-based index of the page the bookmark lands on.
    pub page: usize,
    /// How the page is displayed when the bookmark is followed.
    pub view: DestinationView,
}

/// One bookmark written by [`MutableDocument::set_outlines`] (§12.3.3).
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineEntry {
    /// The `/Title` string.
    pub title: String,
    /// Where the bookmark goes; `None` writes no destination.
    pub destination: Option<OutlineDestination>,
    /// Whether the bookmark starts open (positive `/Count`; meaningful with children).
    pub open: bool,
    /// Whether the title is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the title is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// Child bookmarks, in document order.
    pub children: Vec<OutlineEntry>,
}

/// One bookmark written by [`MutableDocument::set_outlines_with_actions`]
/// (§12.3.3, §12.6): an [`OutlineEntry`] that may also carry a `/A` action.
///
/// An entry may carry either a destination or an action, not both.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionOutlineEntry {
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
    /// Child bookmarks, in document order.
    pub children: Vec<ActionOutlineEntry>,
}

fn convert_entry(entry: &OutlineEntry) -> ActionOutlineEntry {
    ActionOutlineEntry {
        title: entry.title.clone(),
        destination: entry.destination.clone(),
        action: None,
        open: entry.open,
        bold: entry.bold,
        italic: entry.italic,
        children: entry.children.iter().map(convert_entry).collect(),
    }
}

/// Convert destination-only outline entries into action-capable entries.
pub(crate) fn action_entries(entries: &[OutlineEntry]) -> Vec<ActionOutlineEntry> {
    entries.iter().map(convert_entry).collect()
}

/// One page's identity for outline destinations and `/GoTo` actions.
pub(crate) struct OutlinePage {
    pub(crate) id: Option<ObjectId>,
    pub(crate) media_box: Option<Rect>,
}

pub(crate) struct Builder<'a> {
    next: u32,
    page_limit: usize,
    pages: &'a [OutlinePage],
    oc_groups: &'a [ObjectId],
    nodes: BTreeMap<ObjectId, Dictionary>,
    count: usize,
    require_title: bool,
}

impl Builder<'_> {
    fn page_target(&self, index: usize) -> Result<PageTarget> {
        let page = self
            .pages
            .get(index)
            .ok_or_else(|| Error::malformed("an action destination is past the last page"))?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to reference"))?;
        Ok(PageTarget {
            id,
            media_box: page.media_box,
        })
    }

    pub(crate) fn action_object(&self, action: &ActionDetail) -> Result<Object> {
        action_detail_object(
            action,
            |index| self.page_target(index),
            |id| self.oc_groups.iter().any(|group| group.number == id.number),
        )
    }

    pub(crate) fn action_step_object(&self, action: &ActionStep) -> Result<Object> {
        action_step_object(
            action,
            |index| self.page_target(index),
            |id| self.oc_groups.iter().any(|group| group.number == id.number),
        )
    }
}

impl Builder<'_> {
    fn allocate(&mut self) -> Result<ObjectId> {
        let id = ObjectId::new(self.next, 0);
        self.next = self.next.checked_add(1).ok_or(Error::TooMany {
            what: "objects",
            limit: u32::MAX as usize,
        })?;
        Ok(id)
    }

    fn validate_entry<T: OutlineEntryLike>(&mut self, entry: &T, depth: usize) -> Result<()> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("the outline tree is nested too deeply"));
        }
        self.count += 1;
        if self.count > MAX_OUTLINE_NODES {
            return Err(Error::TooMany {
                what: "outline tree nodes",
                limit: MAX_OUTLINE_NODES,
            });
        }
        if self.require_title && entry.title().is_empty() {
            return Err(Error::malformed("an outline title must not be empty"));
        }
        crate::caps::check_text(entry.title())?;
        if entry.destination().is_some() && entry.has_action() {
            return Err(Error::malformed(
                "an outline entry gives both a destination and an action",
            ));
        }
        if let Some(destination) = entry.destination() {
            let page = self
                .pages
                .get(destination.page)
                .ok_or_else(|| Error::malformed("an outline destination is past the last page"))?;
            if page.id.is_none() {
                return Err(Error::malformed("a direct page has no object to reference"));
            }
            validate_view(&destination.view)?;
        }
        if entry.has_action() {
            let _ = entry.action(self)?;
        }
        if let Some(colour) = entry.colour() {
            validate_colour(colour)?;
        }
        Ok(())
    }

    /// Build one sibling level, returning its first id, last id and total
    /// subtree item count.
    fn build_level<T: OutlineEntryLike>(
        &mut self,
        entries: &[T],
        parent: ObjectId,
        depth: usize,
    ) -> Result<(Option<ObjectId>, Option<ObjectId>, usize)> {
        if entries.is_empty() {
            return Ok((None, None, 0));
        }
        if entries.len() > self.page_limit {
            return Err(Error::TooMany {
                what: "the outline tree",
                limit: self.page_limit,
            });
        }
        let mut ids = Vec::with_capacity(entries.len());
        for entry in entries {
            self.validate_entry(entry, depth)?;
            ids.push(self.allocate()?);
        }
        let mut total = 0usize;
        for (index, entry) in entries.iter().enumerate() {
            let id = ids[index];
            let (first, last, children) = self.build_level(entry.children(), id, depth + 1)?;
            let mut dict = Dictionary::new();
            let mut title = PdfString::literal(Vec::new());
            title.set_text_value(entry.title());
            dict.insert("Title", Object::String(title));
            dict.insert("Parent", Object::Reference(parent));
            if index > 0 {
                dict.insert("Prev", Object::Reference(ids[index - 1]));
            }
            if index + 1 < ids.len() {
                dict.insert("Next", Object::Reference(ids[index + 1]));
            }
            if let (Some(first), Some(last)) = (first, last) {
                dict.insert("First", Object::Reference(first));
                dict.insert("Last", Object::Reference(last));
                let signed = if entry.open() {
                    children as i64
                } else {
                    -(children as i64)
                };
                dict.insert("Count", Object::Integer(signed));
            }
            dict.insert("F", Object::Integer(entry.flags()));
            if let Some(colour) = entry.colour() {
                dict.insert(
                    "C",
                    Object::Array(colour.into_iter().map(Object::Real).collect()),
                );
            }
            if let Some(destination) = entry.destination() {
                let page_id = self.pages[destination.page]
                    .id
                    .ok_or_else(|| Error::malformed("a direct page has no object to reference"))?;
                dict.insert("Dest", destination_object(page_id, &destination.view)?);
            }
            if let Some(action) = entry.action(self)? {
                dict.insert("A", action);
            }
            self.nodes.insert(id, dict);
            total += 1 + children;
        }
        Ok((Some(ids[0]), ids.last().copied(), total))
    }
}

/// Build the `/Dest` array for `view` on the page object `page_id`.
pub(crate) fn destination_object(page_id: ObjectId, view: &DestinationView) -> Result<Object> {
    let mut items = Vec::new();
    items.push(Object::Reference(page_id));
    match view {
        DestinationView::Fit => items.push(Object::name("Fit")),
        DestinationView::FitHorizontally(top) => {
            items.push(Object::name("FitH"));
            items.push(optional_number(*top)?);
        }
        DestinationView::FitVertically(left) => {
            items.push(Object::name("FitV"));
            items.push(optional_number(*left)?);
        }
        DestinationView::FitRectangle(rect) => {
            items.push(Object::name("FitR"));
            for &value in rect {
                items.push(number(value)?);
            }
        }
        DestinationView::Xyz { left, top, zoom } => {
            items.push(Object::name("XYZ"));
            items.push(optional_number(*left)?);
            items.push(optional_number(*top)?);
            items.push(optional_number(*zoom)?);
        }
    }
    Ok(Object::Array(items))
}

pub(crate) fn validate_view(view: &DestinationView) -> Result<()> {
    match view {
        DestinationView::Fit => Ok(()),
        DestinationView::FitHorizontally(value) | DestinationView::FitVertically(value) => {
            if let Some(value) = value {
                number(*value)?;
            }
            Ok(())
        }
        DestinationView::FitRectangle(rect) => {
            for &value in rect {
                number(value)?;
            }
            Ok(())
        }
        DestinationView::Xyz { left, top, zoom } => {
            for value in [left, top, zoom].into_iter().flatten() {
                number(*value)?;
            }
            Ok(())
        }
    }
}

fn number(value: f64) -> Result<Object> {
    if !value.is_finite() {
        return Err(Error::malformed("a destination coordinate must be finite"));
    }
    Ok(Object::Real(value))
}

fn optional_number(value: Option<f64>) -> Result<Object> {
    match value {
        Some(value) => number(value),
        None => Ok(Object::Null),
    }
}

/// An outline tree built for a fresh object-number range, before it is
/// written into either a new document or an incremental overlay.
pub(crate) struct OutlineTree {
    pub(crate) root_id: ObjectId,
    pub(crate) root: Dictionary,
    pub(crate) nodes: BTreeMap<ObjectId, Dictionary>,
}

/// Build an outline tree whose object ids start at `base`.
///
/// `page_ids` gives each page's object id in document order (`None` for a
/// direct page, which an outline destination cannot reference). Refuses
/// out-of-range pages, non-finite view values, titles past the text cap,
/// and (when `require_title`) empty titles, trees deeper than the reader
/// accepts and trees past the node cap.
pub(crate) fn build_outline_tree<T: OutlineEntryLike>(
    entries: &[T],
    pages: &[OutlinePage],
    oc_groups: &[ObjectId],
    base: u32,
    page_limit: usize,
    require_title: bool,
) -> Result<OutlineTree> {
    let root_id = ObjectId::new(base, 0);
    let next = base.checked_add(1).ok_or(Error::TooMany {
        what: "objects",
        limit: u32::MAX as usize,
    })?;
    let mut builder = Builder {
        next,
        page_limit,
        pages,
        oc_groups,
        nodes: BTreeMap::new(),
        count: 0,
        require_title,
    };
    let (first, last, count) = builder.build_level(entries, root_id, 0)?;
    let mut root = Dictionary::new();
    root.insert("Type", Object::name("Outlines"));
    if let Some(first) = first {
        root.insert("First", Object::Reference(first));
    }
    if let Some(last) = last {
        root.insert("Last", Object::Reference(last));
    }
    root.insert("Count", Object::Integer(count as i64));
    let nodes = builder.nodes;
    debug_assert_eq!(builder.count, nodes.len());
    debug_assert_eq!(builder.next, root_id.number + 1 + nodes.len() as u32);
    Ok(OutlineTree {
        root_id,
        root,
        nodes,
    })
}

/// Build and install an outline tree from any entry type the outline builder
/// understands, preferring no mutation on failure.
pub(crate) fn write_outline_tree<T: OutlineEntryLike>(
    edit: &mut MutableDocument,
    entries: &[T],
) -> Result<()> {
    if entries.is_empty() {
        return edit.clear_outlines();
    }
    let root_catalog_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let mut catalog = edit
        .get_object(root_catalog_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    let pages = edit.pages()?;
    let outline_pages: Vec<OutlinePage> = pages
        .iter()
        .map(|page| OutlinePage {
            id: page.id,
            media_box: page.media_box,
        })
        .collect();
    let oc_groups = crate::document_edit::declared_oc_groups(edit)?;
    let base = edit.next_object();
    let tree = build_outline_tree(
        entries,
        &outline_pages,
        &oc_groups,
        base,
        edit.base().page_limit(),
        false,
    )?;
    for (id, dict) in tree.nodes {
        edit.set_object(id, Object::Dictionary(dict));
    }
    edit.set_object(tree.root_id, Object::Dictionary(tree.root));
    catalog.insert("Outlines", Object::Reference(tree.root_id));
    edit.set_object(root_catalog_id, Object::Dictionary(catalog));
    Ok(())
}

impl MutableDocument {
    /// Replace the catalog's `/Outlines` tree (§12.3.3).
    ///
    /// Each entry becomes an outline item with `/Title`, `/Parent`, `/Prev`,
    /// `/Next`, `/F` and, when present, `/First`, `/Last`, `/Count` (negative
    /// for a closed subtree) and an explicit `/Dest` array naming the page
    /// object. The root carries `/Type /Outlines`, `/First`, `/Last` and the
    /// total `/Count`. An empty slice removes `/Outlines`.
    ///
    /// Out-of-range pages, direct (id-less) pages, non-finite view values,
    /// titles past the text cap, trees deeper than the reader accepts and
    /// trees past the node cap are refused before the overlay changes.
    pub fn set_outlines(&mut self, entries: &[OutlineEntry]) -> Result<()> {
        let converted = action_entries(entries);
        self.set_outlines_with_actions(&converted)
    }

    /// Replace the catalog's `/Outlines` tree, allowing `/A` actions on items
    /// (§12.3.3, §12.6).
    ///
    /// Like [`MutableDocument::set_outlines`], but each entry may carry an
    /// [`ActionDetail`] instead of a destination. An entry that gives both is
    /// refused, as are an invalid action, an action page past the last page,
    /// an undeclared optional-content group, and every constraint of
    /// [`MutableDocument::set_outlines`]. An empty slice removes `/Outlines`.
    pub fn set_outlines_with_actions(&mut self, entries: &[ActionOutlineEntry]) -> Result<()> {
        write_outline_tree(self, entries)
    }

    /// Remove the catalog's `/Outlines` entry, leaving the old tree in the
    /// base document unreferenced.
    pub fn clear_outlines(&mut self) -> Result<()> {
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        if catalog.remove(b"Outlines").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }
}
