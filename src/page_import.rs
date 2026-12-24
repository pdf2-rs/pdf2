//! Shared cross-document page copying (§7.7.3).
//!
//! A page is the root of a reference graph: `/Contents` streams, `/Resources`
//! fonts and images, `/Annots` widgets and their appearance streams, and every
//! indirect dictionary they reach. Importing copies that graph into fresh
//! object numbers and remaps every internal reference, so the target document
//! gains no references back into the source.
//!
//! The same copier backs [`MutableDocument`](crate::MutableDocument) and
//! [`DocumentBuilder`](crate::DocumentBuilder): one object map is shared across
//! every page in an import, so a resource two pages name is copied once.

use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::document::Document;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::writer_support::rect_object;

/// Deepest object nesting copied from a source page.
pub(crate) const MAX_IMPORT_DEPTH: usize = 128;
/// Most objects one import call may copy into the target document.
pub(crate) const MAX_IMPORT_OBJECTS: usize = 65_536;

/// Object storage shared by [`MutableDocument`] and `DocumentBuilder` during
/// an import.
pub(crate) trait ImportSink {
    /// Store `object` under a fresh object number and return that id.
    fn reserve_import_object(&mut self, object: Object) -> Result<ObjectId>;
    /// Replace the object stored at `id` with `object`.
    fn store_import_object(&mut self, id: ObjectId, object: Object) -> Result<()>;
}

impl ImportSink for MutableDocument {
    fn reserve_import_object(&mut self, object: Object) -> Result<ObjectId> {
        self.try_add_object(object)
    }

    fn store_import_object(&mut self, id: ObjectId, object: Object) -> Result<()> {
        self.set_object(id, object);
        Ok(())
    }
}

/// Validate a source page list before an import mutates its target.
///
/// Every index must name a page in `source`, no index may repeat, and every
/// named page must be an indirect object so it has a page dictionary to copy.
/// An empty list is valid and imports nothing.
pub(crate) fn validate_import_pages(source: &Document, pages: &[usize]) -> Result<()> {
    if pages.is_empty() {
        return Ok(());
    }
    let count = source.page_count()?;
    let mut seen = BTreeSet::new();
    for &index in pages {
        if index >= count {
            return Err(Error::malformed("source page index is past the last page"));
        }
        if !seen.insert(index) {
            return Err(Error::malformed("the source page list repeats a page"));
        }
        if source.page(index)?.id.is_none() {
            return Err(Error::malformed(
                "the source page must be indirect to import it",
            ));
        }
    }
    Ok(())
}

/// Copies pages from one source document, sharing one object map per import.
pub(crate) struct PageImporter<'a> {
    source: &'a Document,
    map: BTreeMap<ObjectId, ObjectId>,
}

impl<'a> PageImporter<'a> {
    /// Start an import from `source`.
    pub(crate) fn new(source: &'a Document) -> Self {
        Self {
            source,
            map: BTreeMap::new(),
        }
    }

    /// Copy page `index` from the source into `target` under `parent`.
    ///
    /// The copied page dictionary drops `/Parent` and article beads (`/B`);
    /// inherited boxes, rotation and resources are materialised on the copy,
    /// and `/Parent` points at `parent`. The page is not attached to a page
    /// tree: the caller updates the parent's `/Kids` and `/Count`.
    pub(crate) fn copy_page<S: ImportSink>(
        &mut self,
        target: &mut S,
        index: usize,
        parent: ObjectId,
    ) -> Result<ObjectId> {
        let page = self.source.page(index)?;
        let source_id = page
            .id
            .ok_or_else(|| Error::malformed("the source page must be indirect to import it"))?;
        if self.map.contains_key(&source_id) {
            return Err(Error::malformed(
                "the source page is imported more than once in one call",
            ));
        }
        let source_dict = self
            .source
            .get_object(source_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the source page is not a dictionary"))?;
        let page_id = target.reserve_import_object(Object::Null)?;
        self.map.insert(source_id, page_id);
        let mut page_dict = Dictionary::new();
        for (name, value) in source_dict.entries() {
            if name.as_slice() == b"Parent" || name.as_slice() == b"B" {
                continue;
            }
            page_dict.insert(name.clone(), self.copy(target, value, 0)?);
        }
        if !page_dict.contains_key(b"MediaBox")
            && let Some(rect) = page.media_box
        {
            page_dict.insert("MediaBox", rect_object(rect));
        }
        if !page_dict.contains_key(b"CropBox")
            && let (Some(crop), Some(media)) = (page.crop_box, page.media_box)
            && (crop.x0 != media.x0
                || crop.y0 != media.y0
                || crop.x1 != media.x1
                || crop.y1 != media.y1)
        {
            page_dict.insert("CropBox", rect_object(crop));
        }
        if !page_dict.contains_key(b"Rotate") && page.rotate != 0 {
            page_dict.insert("Rotate", Object::Integer(page.rotate));
        }
        if !page_dict.contains_key(b"Resources")
            && let Some(resources) = page.resources.clone()
        {
            page_dict.insert(
                "Resources",
                self.copy(target, &Object::Dictionary(resources), 0)?,
            );
        }
        page_dict.insert("Type", Object::Name(b"Page".to_vec()));
        page_dict.insert("Parent", Object::Reference(parent));
        target.store_import_object(page_id, Object::Dictionary(page_dict))?;
        Ok(page_id)
    }

    fn copy<S: ImportSink>(
        &mut self,
        target: &mut S,
        object: &Object,
        depth: usize,
    ) -> Result<Object> {
        if depth > MAX_IMPORT_DEPTH {
            return Err(Error::TooMany {
                what: "page import nesting depth",
                limit: MAX_IMPORT_DEPTH,
            });
        }
        match object {
            Object::Null
            | Object::Boolean(_)
            | Object::Integer(_)
            | Object::Real(_)
            | Object::String(_)
            | Object::Name(_) => Ok(object.clone()),
            Object::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.copy(target, item, depth + 1)?);
                }
                Ok(Object::Array(out))
            }
            Object::Dictionary(dict) => {
                Ok(Object::Dictionary(self.copy_dict(target, dict, depth)?))
            }
            Object::Stream(_) => Err(Error::malformed(
                "a stream inside an imported page must be an indirect object",
            )),
            Object::Reference(id) => self.copy_reference(target, *id, depth),
        }
    }

    fn copy_dict<S: ImportSink>(
        &mut self,
        target: &mut S,
        dict: &Dictionary,
        depth: usize,
    ) -> Result<Dictionary> {
        let mut out = Dictionary::new();
        for (name, value) in dict.entries() {
            out.insert(name.clone(), self.copy(target, value, depth + 1)?);
        }
        Ok(out)
    }

    fn copy_reference<S: ImportSink>(
        &mut self,
        target: &mut S,
        id: ObjectId,
        depth: usize,
    ) -> Result<Object> {
        if let Some(mapped) = self.map.get(&id) {
            return Ok(Object::Reference(*mapped));
        }
        if self.map.len() >= MAX_IMPORT_OBJECTS {
            return Err(Error::TooMany {
                what: "objects imported from a page",
                limit: MAX_IMPORT_OBJECTS,
            });
        }
        let Some(source_object) = self.source_object(id)? else {
            return Ok(Object::Null);
        };
        let new_id = target.reserve_import_object(Object::Null)?;
        self.map.insert(id, new_id);
        let copied = match &source_object {
            Object::Stream(stream) => {
                let dict = self.copy_dict(target, stream.dict(), depth + 1)?;
                if dict.contains_key(b"Crypt") {
                    return Err(Error::malformed(
                        "cannot import a stream using a /Crypt filter",
                    ));
                }
                let data = self.source.stream_bytes(id)?;
                Object::Stream(Stream::new(dict, data))
            }
            other => self.copy(target, other, depth + 1)?,
        };
        target.store_import_object(new_id, copied)?;
        Ok(Object::Reference(new_id))
    }

    fn source_object(&self, id: ObjectId) -> Result<Option<Object>> {
        if !self.source.contains_object(id.number) {
            return Ok(None);
        }
        match self.source.get_object(id) {
            Ok(object) => Ok(Some(object)),
            // A dangling reference inside a resource or annotation dictionary
            // becomes null rather than failing the whole page import.
            Err(Error::Malformed { what, .. }) if what.contains("cross-reference") => Ok(None),
            Err(error) => Err(error),
        }
    }
}
