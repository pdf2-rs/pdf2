//! Authoring document outlines through [`MutableDocument`] (§12.3.3).

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::navigate::{MAX_OUTLINE_DEPTH, MAX_OUTLINE_NODES};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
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
    /// Whether the bookmark starts open (`/F` bit 1).
    pub open: bool,
    /// Whether the title is bold (`/F` bit 2).
    pub bold: bool,
    /// Whether the title is italic (`/F` bit 4).
    pub italic: bool,
    /// Child bookmarks, in document order.
    pub children: Vec<OutlineEntry>,
}

impl OutlineEntry {
    fn flags(&self) -> i64 {
        i64::from(self.open) | (i64::from(self.bold) << 1) | (i64::from(self.italic) << 2)
    }
}

struct Builder<'a> {
    next: u32,
    page_limit: usize,
    pages: &'a [crate::page::Page],
    nodes: BTreeMap<ObjectId, Dictionary>,
    count: usize,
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

    fn validate_entry(&mut self, entry: &OutlineEntry, depth: usize) -> Result<()> {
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
        crate::caps::check_text(&entry.title)?;
        if let Some(destination) = &entry.destination {
            let page = self
                .pages
                .get(destination.page)
                .ok_or_else(|| Error::malformed("an outline destination is past the last page"))?;
            if page.id.is_none() {
                return Err(Error::malformed("a direct page has no object to reference"));
            }
            validate_view(&destination.view)?;
        }
        Ok(())
    }

    /// Build one sibling level, returning its first id, last id and total
    /// subtree item count.
    fn build_level(
        &mut self,
        entries: &[OutlineEntry],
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
            let (first, last, children) = self.build_level(&entry.children, id, depth + 1)?;
            let mut dict = Dictionary::new();
            let mut title = PdfString::literal(Vec::new());
            title.set_text_value(&entry.title);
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
                let signed = if entry.open {
                    children as i64
                } else {
                    -(children as i64)
                };
                dict.insert("Count", Object::Integer(signed));
            }
            dict.insert("F", Object::Integer(entry.flags()));
            if let Some(destination) = &entry.destination {
                let page_id = self.pages[destination.page]
                    .id
                    .ok_or_else(|| Error::malformed("a direct page has no object to reference"))?;
                dict.insert("Dest", self.destination(page_id, &destination.view)?);
            }
            self.nodes.insert(id, dict);
            total += 1 + children;
        }
        Ok((Some(ids[0]), ids.last().copied(), total))
    }

    fn destination(&self, page_id: ObjectId, view: &DestinationView) -> Result<Object> {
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
}

fn validate_view(view: &DestinationView) -> Result<()> {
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
        if entries.is_empty() {
            return self.clear_outlines();
        }
        let root_catalog_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_catalog_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let pages = self.pages()?;
        let base = self.next_object();
        let root_id = ObjectId::new(base, 0);
        let next = base.checked_add(1).ok_or(Error::TooMany {
            what: "objects",
            limit: u32::MAX as usize,
        })?;
        let mut builder = Builder {
            next,
            page_limit: self.base().page_limit(),
            pages: &pages,
            nodes: BTreeMap::new(),
            count: 0,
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
        for (id, dict) in nodes {
            self.set_object(id, Object::Dictionary(dict));
        }
        self.set_object(root_id, Object::Dictionary(root));
        catalog.insert("Outlines", Object::Reference(root_id));
        self.set_object(root_catalog_id, Object::Dictionary(catalog));
        Ok(())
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
