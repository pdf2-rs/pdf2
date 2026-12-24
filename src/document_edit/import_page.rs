//! Importing pages from another document through the editing overlay (§7.7.3).
//!
//! A page is the root of a reference graph: `/Contents` streams, `/Resources`
//! fonts and images, `/Annots` widgets and their appearance streams, and every
//! indirect dictionary they reach. Importing copies that graph into fresh
//! object numbers, remapping every internal reference, and attaches the copy
//! to the target page tree. Shared copying lives in [`crate::page_import`].

use alloc::vec::Vec;

use crate::document::{Document, ObjectSource};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page_import::{PageImporter, validate_import_pages};

/// A page tree walk stops at the same depth as every other page-tree walk.
const MAX_PAGE_TREE_DEPTH: usize = 64;

impl MutableDocument {
    /// Append a copy of page `index` from `source`, including its content,
    /// resources, annotations and every indirect object they reach.
    ///
    /// Objects are copied under fresh numbers and every internal reference is
    /// remapped, so the target document gains no references back into the
    /// source. The source page's `/Parent` and article beads (`/B`) are not
    /// copied; the page is attached to the target page tree and inheritable
    /// boxes, rotation and resources are materialised on the copy. The source
    /// page must be indirect and the target must still be under its page limit.
    /// Any failure rolls the overlay back completely.
    pub fn import_page(&mut self, source: &Document, index: usize) -> Result<ObjectId> {
        let mut ids = self.import_pages(source, &[index])?;
        ids.pop()
            .ok_or_else(|| Error::malformed("page import produced no page"))
    }

    /// Insert a copy of page `page` from `source` at zero-based position
    /// `index` in the target document.
    ///
    /// An index equal to the page count appends the page; any other index
    /// inserts the copy before the page currently at `index` in that page's
    /// `/Kids` array and increments `/Count` on every ancestor. The copied
    /// page carries the same materialised geometry, resources, annotations
    /// and remapped object graph as [`Self::import_page`], and its `/Parent`
    /// is the parent of the page it is inserted before. A direct source page,
    /// an out-of-range index or a target already at its page limit is refused
    /// atomically.
    pub fn import_page_at(
        &mut self,
        index: usize,
        source: &Document,
        page: usize,
    ) -> Result<ObjectId> {
        validate_import_pages(source, &[page])?;
        let count = self.page_count()?;
        if index > count {
            return Err(Error::malformed("page index is past the last page"));
        }
        let limit = self.page_limit();
        if count + 1 > limit {
            return Err(Error::TooMany {
                what: "the page tree",
                limit,
            });
        }
        let (parent_id, target_id) = if index == count {
            (self.pages_id()?, None)
        } else {
            let target = self.page(index)?;
            let target_id = target
                .id
                .ok_or_else(|| Error::malformed("a direct page has no object to insert before"))?;
            let target_dict = self
                .get_object(target_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
            let Some(Object::Reference(parent_id)) = target_dict.get(b"Parent") else {
                return Err(Error::malformed("the page has no indirect /Parent"));
            };
            (*parent_id, Some(target_id))
        };
        self.atomic(|edit| {
            let mut importer = PageImporter::new(source);
            let new_id = importer.copy_page(edit, page, parent_id)?;
            let mut node_id = parent_id;
            for depth in 0..MAX_PAGE_TREE_DEPTH {
                let mut node = edit
                    .get_object(node_id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("a page tree node is not a dictionary"))?;
                if depth == 0 {
                    let mut kids = match node.get(b"Kids") {
                        Some(Object::Array(items)) => items.clone(),
                        Some(kids) => match edit.resolve(Some(kids))?.unwrap_or(Object::Null) {
                            Object::Array(items) => items,
                            _ => return Err(Error::malformed("/Kids must be an array")),
                        },
                        None => return Err(Error::malformed("the page parent has no /Kids")),
                    };
                    match target_id {
                        Some(target_id) => {
                            let position = kids
                                .iter()
                                .position(|kid| {
                                    kid.as_reference().map(|id| id.number) == Some(target_id.number)
                                })
                                .ok_or_else(|| {
                                    Error::malformed("the page is not listed in its parent's /Kids")
                                })?;
                            kids.insert(position, Object::Reference(new_id));
                        }
                        None => kids.push(Object::Reference(new_id)),
                    }
                    node.insert("Kids", Object::Array(kids));
                }
                if let Some(count) = node.get(b"Count").cloned()
                    && let Some(Object::Integer(count)) = edit.resolve(Some(&count))?
                {
                    node.insert("Count", Object::Integer(count + 1));
                }
                let parent = node.get(b"Parent").cloned();
                edit.set_object(node_id, Object::Dictionary(node));
                if let Some(Object::Reference(next)) = parent {
                    node_id = next;
                } else {
                    return Ok(new_id);
                }
            }
            Err(Error::TooMany {
                what: "page tree depth while inserting a page",
                limit: MAX_PAGE_TREE_DEPTH,
            })
        })
    }

    /// Append copies of the selected `pages` from `source` in the given order.
    ///
    /// One object map is shared by the whole call, so an object referenced by
    /// several imported pages is copied once. The list must not repeat a page
    /// and every page must be indirect; an empty list is a no-op. Refusal of
    /// any page, or of the target page limit, leaves the overlay unchanged.
    pub fn import_pages(&mut self, source: &Document, pages: &[usize]) -> Result<Vec<ObjectId>> {
        if pages.is_empty() {
            return Ok(Vec::new());
        }
        validate_import_pages(source, pages)?;
        let count = self.page_count()?;
        let limit = self.page_limit();
        if pages.len() > limit.saturating_sub(count) {
            return Err(Error::TooMany {
                what: "the page tree",
                limit,
            });
        }
        let pages_id = self.pages_id()?;
        self.atomic(|edit| {
            let mut importer = PageImporter::new(source);
            let mut new_ids = Vec::with_capacity(pages.len());
            for &index in pages {
                new_ids.push(importer.copy_page(edit, index, pages_id)?);
            }
            let mut node = match edit.get_object(pages_id)? {
                Object::Dictionary(dict) => dict,
                _ => return Err(Error::malformed("the page tree node is not a dictionary")),
            };
            let mut kids = match node.get(b"Kids") {
                Some(Object::Array(items)) => items.clone(),
                Some(kids) => match edit.resolve(Some(kids))?.unwrap_or(Object::Null) {
                    Object::Array(items) => items,
                    _ => return Err(Error::malformed("/Kids must be an array")),
                },
                None => return Err(Error::malformed("the page tree node has no /Kids")),
            };
            kids.extend(new_ids.iter().map(|id| Object::Reference(*id)));
            node.insert("Kids", Object::Array(kids));
            node.insert("Count", Object::Integer((count + new_ids.len()) as i64));
            edit.set_object(pages_id, Object::Dictionary(node));
            Ok(new_ids)
        })
    }

    /// Append every page of `source`, in source order, in one atomic import.
    ///
    /// One object map is shared across all imported pages, so resources named
    /// by several pages are copied once. A source with no pages is a no-op;
    /// an import that would exceed the target page limit is refused before
    /// the overlay changes.
    pub fn merge_document(&mut self, source: &Document) -> Result<Vec<ObjectId>> {
        let count = source.page_count()?;
        let pages: Vec<usize> = (0..count).collect();
        self.import_pages(source, &pages)
    }
}
