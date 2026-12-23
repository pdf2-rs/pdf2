//! Importing a page and its object graph from another document (§7.7.3).
//!
//! A page is the root of a reference graph: `/Contents` streams, `/Resources`
//! fonts and images, `/Annots` widgets and their appearance streams, and every
//! indirect dictionary they reach. Importing copies that graph into fresh
//! object numbers, remapping every internal reference, and appends the page to
//! the target page tree.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::{Document, ObjectSource};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};

/// Deepest object nesting copied from a source page.
const MAX_IMPORT_DEPTH: usize = 128;
/// Most objects one imported page may copy into the target document.
const MAX_IMPORT_OBJECTS: usize = 65_536;

struct Copier<'a> {
    source: &'a Document,
    map: BTreeMap<ObjectId, ObjectId>,
}

impl Copier<'_> {
    fn copy(
        &mut self,
        target: &mut MutableDocument,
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

    fn copy_dict(
        &mut self,
        target: &mut MutableDocument,
        dict: &Dictionary,
        depth: usize,
    ) -> Result<Dictionary> {
        let mut out = Dictionary::new();
        for (name, value) in dict.entries() {
            out.insert(name.clone(), self.copy(target, value, depth + 1)?);
        }
        Ok(out)
    }

    fn copy_reference(
        &mut self,
        target: &mut MutableDocument,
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
        let new_id = target.try_add_object(Object::Null)?;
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
        target.set_object(new_id, copied);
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

fn rect_object(rect: crate::page::Rect) -> Object {
    Object::Array(vec![
        Object::Real(rect.x0),
        Object::Real(rect.y0),
        Object::Real(rect.x1),
        Object::Real(rect.y1),
    ])
}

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
        let page = source.page(index)?;
        let source_id = page
            .id
            .ok_or_else(|| Error::malformed("the source page must be indirect to import it"))?;
        let count = self.page_count()?;
        let limit = self.page_limit();
        if count + 1 > limit {
            return Err(Error::TooMany {
                what: "the page tree",
                limit,
            });
        }
        let source_dict = source
            .get_object(source_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the source page is not a dictionary"))?;
        let pages_id = self.pages_id()?;
        self.atomic(|edit| {
            let new_page_id = edit.try_add_object(Object::Null)?;
            let mut copier = Copier {
                source,
                map: BTreeMap::new(),
            };
            copier.map.insert(source_id, new_page_id);
            let mut page_dict = Dictionary::new();
            for (name, value) in source_dict.entries() {
                if name.as_slice() == b"Parent" || name.as_slice() == b"B" {
                    continue;
                }
                page_dict.insert(name.clone(), copier.copy(edit, value, 0)?);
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
                    copier.copy(edit, &Object::Dictionary(resources), 0)?,
                );
            }
            page_dict.insert("Type", Object::Name(b"Page".to_vec()));
            page_dict.insert("Parent", Object::Reference(pages_id));
            edit.set_object(new_page_id, Object::Dictionary(page_dict));
            let mut pages = match edit.get_object(pages_id)? {
                Object::Dictionary(dict) => dict,
                _ => return Err(Error::malformed("the page tree node is not a dictionary")),
            };
            let mut kids = match pages.get(b"Kids") {
                Some(Object::Array(items)) => items.clone(),
                Some(kids) => match edit.resolve(Some(kids))?.unwrap_or(Object::Null) {
                    Object::Array(items) => items,
                    _ => return Err(Error::malformed("/Kids must be an array")),
                },
                None => return Err(Error::malformed("the page tree node has no /Kids")),
            };
            kids.push(Object::Reference(new_page_id));
            let total = count + 1;
            pages.insert("Kids", Object::Array(kids));
            pages.insert("Count", Object::Integer(total as i64));
            edit.set_object(pages_id, Object::Dictionary(pages));
            Ok(new_page_id)
        })
    }
}
