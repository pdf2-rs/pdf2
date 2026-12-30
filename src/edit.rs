//! Editing an opened document (§7.5.6 Incremental Updates).
//!
//! An edit is a copy-on-write overlay: [`MutableDocument`] holds the changed and
//! deleted objects, the base [`Document`] keeps answering with the file as it was
//! read, and a save appends to the base's bytes instead of rewriting them. The
//! model is decided in `docs/adr/0006-editing-mutation-model.md`.
//!
//! ```
//! # fn main() -> pdf2::Result<()> {
//! let bytes = std::fs::read("tests/fixtures/text.pdf")?;
//! let base = pdf2::Document::open(bytes.clone())?;
//! let before = base.page_count()?;
//!
//! let mut edit = pdf2::MutableDocument::new(base);
//! edit.add_page(b"BT /F1 12 Tf 72 720 Td (a page added by an edit) Tj ET")?;
//! assert_eq!(edit.page_count()?, before + 1);
//! assert_eq!(edit.base().page_count()?, before);
//!
//! let saved = edit.save_incremental()?;
//! assert!(saved.starts_with(&bytes), "an update appends, it never rewrites");
//! let reopened = pdf2::Document::open(&saved[..])?;
//! assert_eq!(reopened.page_count()?, before + 1);
//! # Ok(())
//! # }
//! ```
//!
//! Reading goes through the overlay first and the base second, so every reader
//! that takes a [`Document`] keeps working on the unedited file — the base is
//! never modified.
use crate::document::{Document, ObjectSource, XrefEntry};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};
use crate::page::Page;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

/// The highest object number an incremental update can address.
const MAX_OBJECT_NUMBER: u32 = u32::MAX;

/// What one overlay mutation replaced, so a failed transaction can undo it.
#[derive(Debug)]
struct Undo {
    id: ObjectId,
    previous: Option<Object>,
    deleted: bool,
    next_object: u32,
    exhausted: bool,
    info: Option<ObjectId>,
}

/// Mutations recorded while a transaction is open.
#[derive(Debug)]
struct Journal {
    undo: Vec<Undo>,
}

/// A document being edited, overlaid on the one that was opened.
///
/// Changes are recorded by object id; nothing is written until a save, and the
/// base document stays readable and unchanged (ADR 0006).
#[derive(Debug)]
pub struct MutableDocument {
    base: Document,
    changes: BTreeMap<ObjectId, Object>,
    deleted: BTreeSet<u32>,
    next_object: u32,
    /// Set once the highest object number is used (or the base declares more
    /// numbers than `u32` can address), so adding another object fails instead
    /// of reusing or wrapping a number.
    exhausted: bool,
    info: Option<ObjectId>,
    journal: Option<Journal>,
}
impl MutableDocument {
    /// Overlay edits on an opened document.
    ///
    /// New object numbers start at the base's `/Size`, which is one past the
    /// highest number the file used, and never reuse one: a saved file grows
    /// monotonically (§7.5.6).
    pub fn new(base: Document) -> Self {
        let mut next_object = 1_u32;
        let mut exhausted = false;
        if let Some(Object::Integer(size)) = base.trailer().get(b"Size")
            && *size > 0
        {
            match u32::try_from(*size) {
                Ok(size) => next_object = size,
                // /Size is one past the highest number; a value past u32::MAX
                // means the next number cannot be represented (a recovered
                // trailer for an object at u32::MAX has /Size 4294967296).
                Err(_) => {
                    next_object = MAX_OBJECT_NUMBER;
                    exhausted = true;
                }
            }
        }
        match base.base_xref().keys().next_back().copied() {
            // The highest addressable number is already in use.
            Some(number) if number == MAX_OBJECT_NUMBER => {
                next_object = MAX_OBJECT_NUMBER;
                exhausted = true;
            }
            Some(number) => next_object = next_object.max(number + 1),
            None => {}
        }
        Self {
            changes: BTreeMap::new(),
            deleted: BTreeSet::new(),
            next_object,
            exhausted,
            info: None,
            journal: None,
            base,
        }
    }
    /// The document as it was opened, unchanged.
    pub fn base(&self) -> &Document {
        &self.base
    }
    /// The objects this edit has changed or added, by id.
    pub fn changes(&self) -> &BTreeMap<ObjectId, Object> {
        &self.changes
    }
    /// The object numbers this edit has deleted.
    pub fn deleted(&self) -> &BTreeSet<u32> {
        &self.deleted
    }
    /// The number the next added object will take.
    pub fn next_object(&self) -> u32 {
        self.next_object
    }
    /// The trailer's `/Info` entry as the overlay leaves it: the object this
    /// edit assigned, or the base trailer's entry.
    pub(crate) fn current_info_entry(&self) -> Option<Object> {
        match self.info {
            Some(id) => Some(Object::Reference(id)),
            None => self.base.trailer().get(b"Info").cloned(),
        }
    }
    /// Point the trailer's `/Info` entry at `id` on save.
    pub(crate) fn set_current_info(&mut self, id: ObjectId) {
        self.info = Some(id);
    }
    /// Fetch an object, through the overlay first and the base second.
    ///
    /// A deleted object reads as absent — the same answer a free entry gives
    /// from the base document.
    pub fn get_object(&self, id: ObjectId) -> Result<Object> {
        if self.deleted.contains(&id.number) {
            return Err(Error::malformed("object was deleted by an edit"));
        }
        match self.changes.get(&id) {
            Some(object) => Ok(object.clone()),
            None => self.base.get_object(id),
        }
    }
    /// Replace or add the object at `id`.
    ///
    /// The id keeps its number, which is what an incremental update relies on
    /// (`7.5.6` NOTE 3: the most recent copy of a number wins).
    pub fn set_object(&mut self, id: ObjectId, object: Object) {
        self.record_change(id);
        self.deleted.remove(&id.number);
        if id.number == MAX_OBJECT_NUMBER {
            self.next_object = MAX_OBJECT_NUMBER;
            self.exhausted = true;
        } else {
            self.next_object = self.next_object.max(id.number + 1);
        }
        self.changes.insert(id, object);
    }
    /// Add an object under a fresh number and return its id.
    ///
    /// This is the infallible legacy form; use [`Self::try_add_object`] when
    /// the base document may already use the highest addressable object number
    /// (or declare `/Size 4294967296`), where no fresh number exists. In that
    /// exhausted state this returns `u32::MAX` without storing anything.
    pub fn add_object(&mut self, object: Object) -> ObjectId {
        self.try_add_object(object)
            .unwrap_or(ObjectId::new(MAX_OBJECT_NUMBER, 0))
    }
    /// Add an object under a fresh number, refusing when the base document has
    /// already consumed every representable object number.
    pub fn try_add_object(&mut self, object: Object) -> Result<ObjectId> {
        if self.exhausted {
            return Err(Error::TooMany {
                what: "object numbers",
                limit: MAX_OBJECT_NUMBER as usize,
            });
        }
        let id = ObjectId::new(self.next_object, 0);
        self.record_change(id);
        if self.next_object == MAX_OBJECT_NUMBER {
            self.exhausted = true;
        } else {
            self.next_object += 1;
        }
        self.changes.insert(id, object);
        Ok(id)
    }
    /// Snapshot `id`'s overlay state before a transaction mutates it.
    fn record_change(&mut self, id: ObjectId) {
        if self.journal.is_none() {
            return;
        }
        let entry = Undo {
            id,
            previous: self.changes.get(&id).cloned(),
            deleted: self.deleted.contains(&id.number),
            next_object: self.next_object,
            exhausted: self.exhausted,
            info: self.info,
        };
        if let Some(journal) = &mut self.journal {
            journal.undo.push(entry);
        }
    }
    /// Restore one logged mutation.
    fn rollback(&mut self, entry: Undo) {
        self.next_object = entry.next_object;
        self.exhausted = entry.exhausted;
        self.info = entry.info;
        match entry.previous {
            Some(object) => {
                self.changes.insert(entry.id, object);
            }
            None => {
                self.changes.remove(&entry.id);
            }
        }
        if entry.deleted {
            self.deleted.insert(entry.id.number);
        } else {
            self.deleted.remove(&entry.id.number);
        }
    }
    /// Run `work`, rolling back every overlay mutation if it returns an error.
    ///
    /// Transactions nest: an inner failure undoes only the inner mutations.
    pub(crate) fn atomic<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let outer = self.journal.is_none();
        if outer {
            self.journal = Some(Journal { undo: Vec::new() });
        }
        let mark = self
            .journal
            .as_ref()
            .map_or(0, |journal| journal.undo.len());
        match work(self) {
            Ok(value) => {
                if outer {
                    self.journal = None;
                }
                Ok(value)
            }
            Err(error) => {
                let mut undo = self
                    .journal
                    .take()
                    .map_or_else(Vec::new, |journal| journal.undo);
                while undo.len() > mark {
                    if let Some(entry) = undo.pop() {
                        self.rollback(entry);
                    }
                }
                if !outer {
                    self.journal = Some(Journal { undo });
                }
                Err(error)
            }
        }
    }
    /// Attach a new XMP metadata packet to the catalog (§14.3.2).
    ///
    /// Writes the packet as a fresh `/Type /Metadata /Subtype /XML` stream and
    /// points the catalog's `/Metadata` at it. An existing metadata stream is
    /// left in the base; the new one supersedes it through the overlay.
    /// Refuses a catalog that is not an indirect dictionary.
    pub fn set_metadata(&mut self, xmp: &[u8]) -> Result<()> {
        if xmp.len() > crate::metadata::MAX_XMP_BYTES {
            return Err(Error::TooMany {
                what: "XMP metadata bytes",
                limit: crate::metadata::MAX_XMP_BYTES,
            });
        }
        let root_id = match self.base.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let mut stream_dict = Dictionary::new();
        stream_dict.insert("Type", Object::Name(b"Metadata".to_vec()));
        stream_dict.insert("Subtype", Object::Name(b"XML".to_vec()));
        let stream_id =
            self.try_add_object(Object::Stream(Stream::new(stream_dict, xmp.to_vec())))?;
        catalog.insert("Metadata", Object::Reference(stream_id));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }
    /// Delete an object.
    ///
    /// An object this edit added is dropped outright; one the base holds becomes
    /// an `f` row in the appended section, which is how a deletion is expressed
    /// without touching the original bytes.
    pub fn delete_object(&mut self, id: ObjectId) {
        self.record_change(id);
        let was_added = self.changes.remove(&id).is_some() && !self.base.contains_object(id.number);
        if !was_added && self.base.contains_object(id.number) {
            self.deleted.insert(id.number);
        }
    }
    /// The page tree as this edit leaves it.
    pub fn pages(&self) -> Result<Vec<Page>> {
        crate::page::pages_of(self)
    }
    /// How many pages the document has after the edits.
    pub fn page_count(&self) -> Result<usize> {
        Ok(self.pages()?.len())
    }
    /// The page at `index`, counting from zero, after the edits.
    pub fn page(&self, index: usize) -> Result<Page> {
        self.pages()?
            .into_iter()
            .nth(index)
            .ok_or(Error::malformed("page index is past the last page"))
    }
    /// Set a page's `/MediaBox` to `rect` (7.7.3.3).
    ///
    /// The box is written as four numbers on the page object, overriding an
    /// inherited box. Non-finite coordinates, overflowing extents, a page whose
    /// dictionary is direct or an index past the last page are refused.
    pub fn set_page_media_box(&mut self, index: usize, rect: crate::Rect) -> Result<()> {
        self.write_page_box(index, b"MediaBox", rect)
    }
    /// Set a page's `/CropBox` to `rect` (7.7.3.3).
    ///
    /// The box is written as four numbers on the page object, overriding an
    /// inherited box. Non-finite coordinates, overflowing extents, a page whose
    /// dictionary is direct or an index past the last page are refused.
    pub fn set_page_crop_box(&mut self, index: usize, rect: crate::Rect) -> Result<()> {
        self.write_page_box(index, b"CropBox", rect)
    }
    /// Set a page's `/TrimBox` to `rect` (7.7.3.3).
    ///
    /// Written as four numbers on the page object, overriding any inherited
    /// value; non-finite coordinates, overflowing extents, a direct page or an
    /// out-of-range index are refused.
    pub fn set_page_trim_box(&mut self, index: usize, rect: crate::Rect) -> Result<()> {
        self.write_page_box(index, b"TrimBox", rect)
    }
    /// Set a page's `/BleedBox` to `rect` (7.7.3.3).
    pub fn set_page_bleed_box(&mut self, index: usize, rect: crate::Rect) -> Result<()> {
        self.write_page_box(index, b"BleedBox", rect)
    }
    /// Set a page's `/ArtBox` to `rect` (7.7.3.3).
    pub fn set_page_art_box(&mut self, index: usize, rect: crate::Rect) -> Result<()> {
        self.write_page_box(index, b"ArtBox", rect)
    }
    fn write_page_box(&mut self, index: usize, key: &[u8], rect: crate::Rect) -> Result<()> {
        let rect = crate::Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
        if !rect.x0.is_finite()
            || !rect.y0.is_finite()
            || !rect.x1.is_finite()
            || !rect.y1.is_finite()
            || !rect.width().is_finite()
            || !rect.height().is_finite()
        {
            return Err(Error::malformed(
                "a page box must have finite coordinates and extents",
            ));
        }
        let page = self.page(index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let values = [rect.x0, rect.y0, rect.x1, rect.y1]
            .into_iter()
            .map(Object::Real)
            .collect();
        dict.insert(key.to_vec(), Object::Array(values));
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }
    /// Set the page's `/Rotate` value to `degrees`, normalised into 0-359.
    ///
    /// `degrees` must be a multiple of 90; a page whose dictionary is direct
    /// (no object id) or an index past the last page is refused.
    pub fn set_page_rotation(&mut self, index: usize, degrees: i64) -> Result<()> {
        if degrees % 90 != 0 {
            return Err(Error::malformed("/Rotate must be a multiple of 90"));
        }
        let page = self.page(index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to rotate"))?;
        let mut dict = self
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let normalised = degrees.rem_euclid(360);
        dict.insert("Rotate", Object::Integer(normalised));
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }
    /// Add a page drawing `content` to the end of the page tree.
    ///
    /// The page inherits its box and resources from the page tree when it can, so
    /// a page added to a landscape document is landscape. The page tree's
    /// `/Count` is updated with it, and the addition counts against the document's
    /// page ceiling (§7.7.3.2).
    pub fn add_page(&mut self, content: impl Into<Vec<u8>>) -> Result<ObjectId> {
        let pages_id = self.pages_id()?;
        let mut pages = match self.get_object(pages_id)? {
            Object::Dictionary(dict) => dict,
            _ => return Err(Error::malformed("the page tree node is not a dictionary")),
        };
        let count = self.page_count()?;
        let limit = self.page_limit();
        if count + 1 > limit {
            return Err(Error::TooMany {
                what: "the page tree",
                limit,
            });
        }
        // A page states its own box or inherits one; taking the first page's
        // effective box is what makes the new page match the document rather than
        // the standard's default.
        let inherited_media_box = match self.page(0) {
            Ok(first) => first.media_box,
            Err(_) => None,
        };
        let media_box = match pages.get(b"MediaBox") {
            Some(Object::Array(items)) => Some(Object::Array(items.clone())),
            _ => inherited_media_box.map(|rect| {
                Object::Array(vec![
                    Object::Real(rect.x0),
                    Object::Real(rect.y0),
                    Object::Real(rect.x1),
                    Object::Real(rect.y1),
                ])
            }),
        };
        let resources = match pages.get(b"Resources") {
            Some(resources) => Some(resources.clone()),
            None => match self.page(0) {
                Ok(first) => first.resources.map(Object::Dictionary),
                Err(_) => None,
            },
        };
        let content = content.into();
        let mut content_dict = Dictionary::new();
        content_dict.insert("Length", Object::Integer(content.len() as i64));
        let content_id = self.try_add_object(Object::Stream(Stream::new(content_dict, content)))?;
        let mut page = Dictionary::new();
        page.insert("Type", Object::Name(b"Page".to_vec()));
        page.insert("Parent", Object::Reference(pages_id));
        page.insert("Contents", Object::Reference(content_id));
        if let Some(media_box) = media_box {
            page.insert("MediaBox", media_box);
        }
        if let Some(resources) = resources {
            page.insert("Resources", resources);
        }
        let page_id = self.try_add_object(Object::Dictionary(page))?;
        let mut kids = match pages.get(b"Kids") {
            Some(Object::Array(items)) => items.clone(),
            Some(kids) => match self.resolve(Some(kids))?.unwrap_or(Object::Null) {
                Object::Array(items) => items,
                _ => return Err(Error::malformed("/Kids must be an array")),
            },
            None => return Err(Error::malformed("the page tree node has no /Kids")),
        };
        kids.push(Object::Reference(page_id));
        pages.insert("Kids", Object::Array(kids));
        pages.insert("Count", Object::Integer((count + 1) as i64));
        self.set_object(pages_id, Object::Dictionary(pages));
        Ok(page_id)
    }
    /// Remove the page at `index` from the page tree.
    ///
    /// Deletes the page object and removes its reference from the immediate
    /// parent's `/Kids`, decrementing `/Count` on that node and every ancestor
    /// reached through `/Parent` (bounded to 64 levels). The change is written
    /// by [`MutableDocument::save_incremental`] as a deletion row for the page
    /// and replacement dictionaries for the updated tree nodes.
    ///
    /// Refuses an index past the last page, a direct (id-less) page, or a page
    /// whose parent does not list it.
    pub fn remove_page(&mut self, index: usize) -> Result<()> {
        let page = self.page(index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to remove"))?;
        let page_dict = self
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let Some(Object::Reference(parent_id)) = page_dict.get(b"Parent") else {
            return Err(Error::malformed("the page has no indirect /Parent"));
        };
        let mut node_id = *parent_id;
        let mut direct_parent = true;
        for depth in 0..64 {
            let mut node = self
                .get_object(node_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("a page tree node is not a dictionary"))?;
            if direct_parent {
                let mut kids = match node.get(b"Kids") {
                    Some(Object::Array(items)) => items.clone(),
                    Some(kids) => match self.resolve(Some(kids))?.unwrap_or(Object::Null) {
                        Object::Array(items) => items,
                        _ => return Err(Error::malformed("/Kids must be an array")),
                    },
                    None => return Err(Error::malformed("the page parent has no /Kids")),
                };
                let before = kids.len();
                kids.retain(|kid| kid.as_reference().map(|id| id.number) != Some(page_id.number));
                if kids.len() == before {
                    return Err(Error::malformed(
                        "the page is not listed in its parent's /Kids",
                    ));
                }
                node.insert("Kids", Object::Array(kids));
            }
            if let Some(count) = node.get(b"Count").cloned()
                && let Some(Object::Integer(count)) = self.resolve(Some(&count))?
            {
                node.insert("Count", Object::Integer((count - 1).max(0)));
            }
            let parent = node.get(b"Parent").cloned();
            self.set_object(node_id, Object::Dictionary(node));
            if let Some(Object::Reference(next)) = parent {
                node_id = next;
                direct_parent = false;
            } else {
                self.delete_object(page_id);
                return Ok(());
            }
            let _ = depth;
        }
        Err(Error::TooMany {
            what: "page tree depth while removing a page",
            limit: 64,
        })
    }
    /// Save the edits as an incremental update (§7.5.6).
    ///
    /// The returned bytes begin with the base document's bytes, byte for byte —
    /// which is what keeps a signature over the original valid and makes a failed
    /// save harmless — and continue with each changed or added object, one
    /// classic cross-reference section covering exactly those numbers (`f` rows
    /// for the deleted ones), a trailer carrying `/Size`, `/Prev` and the base's
    /// first `/ID` string, then `startxref` and its own `%%EOF`.
    ///
    /// An encrypted base is written encrypted: each appended object goes through
    /// the base's handler with its own object number, because revisions 2–4
    /// derive the key from it (§7.6.4, ADR 0006 §5). An object taken from an
    /// encrypted base and set back untouched is encrypted again, so a caller
    /// changing a stream should write the payload it means to store.
    pub fn save_incremental(&self) -> Result<Vec<u8>> {
        // The ceiling comes before the bytes: a save that would write a document
        // this crate then refuses to read is a bug, and a caller cannot see the
        // file, so there is nothing to do with the bytes but discard them.
        let writing = self.changes.len();
        let limit = self.base.object_limit();
        if writing > limit {
            return Err(Error::TooMany {
                what: "the number of objects an update writes",
                limit,
            });
        }
        let mut out = self.base.base_bytes().to_vec();
        if !out.ends_with(b"\n") {
            out.push(b'\n');
        }
        let mut written: BTreeMap<u32, (usize, u16)> = BTreeMap::new();
        for (id, object) in &self.changes {
            let offset = out.len();
            // An encrypted base encrypts what is appended to it with the same
            // handler and, for revisions 2–4, the same per-object key: the
            // trailer still names `/Encrypt`, so a reader will decrypt these.
            let object = match self.base.base_encryption() {
                Some(handler) => &handler.encrypt_object_at(object, *id)?,
                None => object,
            };
            match object {
                Object::Stream(stream) => {
                    crate::writer::write_stream_object(id.number, stream, &mut out);
                }
                other => {
                    out.extend_from_slice(
                        format!("{} {} obj\n", id.number, id.generation).as_bytes(),
                    );
                    other.write_to(&mut out);
                    out.extend_from_slice(b"\nendobj\n");
                }
            }
            written.insert(id.number, (offset, id.generation));
        }

        let xref_offset = out.len();
        self.write_appended_xref(&mut out, &written);
        let trailer = self.appended_trailer(&out);
        out.extend_from_slice(b"trailer\n");
        Object::Dictionary(trailer).write_to(&mut out);
        out.extend_from_slice(format!("\nstartxref\n{xref_offset}\n%%EOF\n").as_bytes());
        Ok(out)
    }

    /// One classic cross-reference section over exactly the numbers this save
    /// wrote: `n` rows for the new copies, `f` rows for the deletions, grouped
    /// into consecutive subsections (`7.5.4`).
    fn write_appended_xref(&self, out: &mut Vec<u8>, written: &BTreeMap<u32, (usize, u16)>) {
        let mut freed: BTreeMap<u32, u16> = BTreeMap::new();
        for number in &self.deleted {
            // A deletion increments the generation, which is what stops a stale
            // reference from resolving to whatever occupies the number next.
            let generation = match self.base.base_xref().get(number) {
                Some(XrefEntry::InUse { generation, .. })
                | Some(XrefEntry::Free { generation }) => generation.saturating_add(1),
                _ => 1,
            };
            freed.insert(*number, generation);
        }
        let mut numbers: Vec<u32> = written.keys().chain(freed.keys()).copied().collect();
        numbers.sort_unstable();
        numbers.dedup();

        out.extend_from_slice(b"xref\n");
        let mut index = 0;
        while index < numbers.len() {
            let mut end = index;
            while end + 1 < numbers.len() && numbers[end].checked_add(1) == Some(numbers[end + 1]) {
                end += 1;
            }
            out.extend_from_slice(format!("{} {}\n", numbers[index], end - index + 1).as_bytes());
            for number in &numbers[index..=end] {
                match written.get(number) {
                    Some((offset, generation)) => out.extend_from_slice(
                        format!("{offset:010} {generation:05} n\r\n").as_bytes(),
                    ),
                    None => {
                        let generation = freed.get(number).copied().unwrap_or(1);
                        out.extend_from_slice(
                            format!("0000000000 {generation:05} f\r\n").as_bytes(),
                        );
                    }
                }
            }
            index = end + 1;
        }
    }

    /// The base trailer minus `/Prev`, with `/Size`, `/Prev` and `/ID` composed
    /// the way `14.4` and `7.5.6` require: the first identifier string survives
    /// the update unchanged, the second is new.
    fn appended_trailer(&self, written: &[u8]) -> Dictionary {
        let mut trailer = Dictionary::new();
        for (key, value) in self.base.trailer().iter() {
            // An xref stream's dictionary doubles as its trailer, so it carries
            // stream and row-layout keys that must not leak into a classic
            // trailer; a hybrid section's /XRefStm points at that section and is
            // reached again through /Prev.
            if matches!(
                key,
                b"Prev"
                    | b"XRefStm"
                    | b"Type"
                    | b"W"
                    | b"Index"
                    | b"Filter"
                    | b"DecodeParms"
                    | b"Length"
                    | b"F"
                    | b"FFilter"
                    | b"FDecodeParms"
                    | b"DL"
            ) {
                continue;
            }
            trailer.insert(key.to_vec(), value.clone());
        }
        let highest = self
            .changes
            .keys()
            .map(|id| u64::from(id.number) + 1)
            .max()
            .unwrap_or(0);
        let base_highest = self
            .base
            .base_xref()
            .keys()
            .next_back()
            .map_or(0, |number| u64::from(*number) + 1);
        let size = match self.base.trailer().get(b"Size") {
            Some(Object::Integer(size)) if *size > 0 => {
                (*size as u64).max(u64::from(self.next_object))
            }
            _ => u64::from(self.next_object),
        }
        .max(highest)
        .max(base_highest);
        trailer.insert(
            "Size",
            Object::Integer(i64::try_from(size).unwrap_or(i64::MAX)),
        );
        if let Ok(previous) = self.base.base_startxref() {
            trailer.insert("Prev", Object::Integer(previous as i64));
        }
        if let Some(info) = self.info {
            trailer.insert("Info", Object::Reference(info));
        }
        if let Some(Object::Array(mut ids)) = self.base.trailer().get(b"ID").cloned()
            && ids.len() == 2
        {
            let digest = fingerprint(written);
            ids[1] = Object::String(PdfString::hex(digest.to_vec()));
            trailer.insert("ID", Object::Array(ids));
        }
        trailer
    }

    /// Write `/V` by name (12.7.4); text and choice fields write an appearance
    /// when their inherited `/DA` and `/DR /Font` resolve, or set
    /// `/NeedAppearances` according to `need_appearances`. Refuses unknown,
    /// read-only, button and signature fields.
    pub fn set_text(
        &mut self,
        name: &str,
        value: &str,
        need_appearances: Option<bool>,
    ) -> Result<()> {
        self.atomic(|edit| edit.set_text_inner(name, value, need_appearances))
    }

    fn set_text_inner(
        &mut self,
        name: &str,
        value: &str,
        need_appearances: Option<bool>,
    ) -> Result<()> {
        crate::caps::check_text(value)?;
        let fields = crate::forms::fields(&self.base)?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        match field.kind {
            crate::forms::FieldKind::Text | crate::forms::FieldKind::Choice => {}
            crate::forms::FieldKind::Button => {
                return Err(Error::form(format!(
                    "field `{name}` is a button; use set_button"
                )));
            }
            crate::forms::FieldKind::Signature => {
                return Err(Error::form(format!(
                    "field `{name}` is a signature and cannot be filled"
                )));
            }
        }
        let field = self.overlay_field(field)?;
        if field.is_read_only() {
            return Err(Error::form(format!("field `{name}` is read-only")));
        }
        let regenerate = need_appearances != Some(true);
        let regenerated = if regenerate {
            self.regenerate_text_appearance(&field, value)?
        } else {
            false
        };
        if regenerate && !regenerated && need_appearances == Some(false) {
            return Err(Error::form(format!(
                "field `{name}` cannot regenerate its appearance"
            )));
        }
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        let mut stored = alloc::string::String::from(value);
        if field.kind == crate::forms::FieldKind::Choice {
            let options = self.choice_options_overlay(&field)?;
            let matched = options.as_ref().and_then(|options| {
                options
                    .iter()
                    .enumerate()
                    .find(|(_, option)| option.export == value || option.display == value)
            });
            match matched {
                Some((index, option)) => {
                    stored = option.export.clone();
                    dict.insert(
                        "I",
                        Object::Array(vec![Object::Integer(
                            i64::try_from(index).unwrap_or(i64::MAX),
                        )]),
                    );
                }
                None => {
                    dict.remove(b"I");
                }
            }
        }
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(&stored);
        dict.insert("V", Object::String(string));
        self.set_object(id, Object::Dictionary(dict));
        let need = match need_appearances {
            Some(true) => true,
            Some(false) => false,
            None => !regenerated,
        };
        if need {
            self.set_need_appearances(true)?;
        } else if regenerated {
            self.clear_need_appearances()?;
        }
        Ok(())
    }

    /// Clear an existing `/AcroForm /NeedAppearances true` after regenerating
    /// the appearance; leaves an absent key absent.
    pub(crate) fn clear_need_appearances(&mut self) -> Result<()> {
        let acro_id = match self.acro_form_id() {
            Ok(id) => id,
            Err(_) => return Ok(()),
        };
        let Some(mut dict) = self.get_object(acro_id)?.as_dict().cloned() else {
            return Ok(());
        };
        if dict.get(b"NeedAppearances") == Some(&Object::Boolean(true)) {
            dict.remove(b"NeedAppearances");
            self.set_object(acro_id, Object::Dictionary(dict));
        }
        Ok(())
    }

    /// Set `/DV` by name (12.7.4), leaving `/V` and appearance untouched;
    /// refusals name the unknown, signature, or invalid-state field. The
    /// value is capped at the reader's text limit.
    pub fn set_default(&mut self, name: &str, value: &str) -> Result<()> {
        crate::caps::check_text(value)?;
        let fields = crate::forms::fields(&self.base)?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        if field.kind == crate::forms::FieldKind::Signature {
            return Err(Error::form(format!(
                "field `{name}` is a signature and cannot be filled"
            )));
        }
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match field.kind {
            crate::forms::FieldKind::Button => {
                let mut carried = false;
                for widget in &field.widgets {
                    let Some(widget_id) = widget.id else {
                        continue;
                    };
                    if let Some(states) = self.ap_states(widget_id)?
                        && states
                            .iter()
                            .any(|(state_name, _)| state_name.as_slice() == value.as_bytes())
                    {
                        carried = true;
                        break;
                    }
                }
                if !carried {
                    return Err(Error::form(format!(
                        "the /AP of field `{name}` does not carry a state named `{value}`"
                    )));
                }
                dict.insert("DV", Object::name(value));
            }
            crate::forms::FieldKind::Choice => {
                let overlaid = self.overlay_field(field)?;
                let stored = match self.choice_options_overlay(&overlaid)? {
                    Some(options) => options
                        .into_iter()
                        .find(|option| option.export == value || option.display == value)
                        .map_or_else(
                            || alloc::string::String::from(value),
                            |option| option.export,
                        ),
                    None => alloc::string::String::from(value),
                };
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(&stored);
                dict.insert("DV", Object::String(string));
            }
            crate::forms::FieldKind::Text => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(value);
                dict.insert("DV", Object::String(string));
            }
            crate::forms::FieldKind::Signature => unreachable!(),
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear a field's read-only flag (`/Ff` bit 1, 12.7.4.1).
    ///
    /// Keeps the field's other flags and writes the resulting `/Ff` on the
    /// field's own object so it overrides an inherited value.
    pub fn set_field_read_only(&mut self, name: &str, read_only: bool) -> Result<()> {
        self.set_field_flag(name, 1, read_only)
    }

    /// Set or clear `/Ff` bit 2 (required) on a form field, preserving every
    /// other flag bit. Refuses an unknown field name.
    pub fn set_field_required(&mut self, name: &str, required: bool) -> Result<()> {
        self.set_field_flag(name, 2, required)
    }

    /// Set or clear `/Ff` bit 3 (no-export) on a form field, preserving every
    /// other flag bit. Refuses an unknown field name.
    pub fn set_field_no_export(&mut self, name: &str, no_export: bool) -> Result<()> {
        self.set_field_flag(name, 4, no_export)
    }

    /// Set or clear `/Ff` bit 13 (multi-line) on a text field, preserving every
    /// other flag bit. Refuses an unknown field name.
    pub fn set_field_multiline(&mut self, name: &str, multiline: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 12, multiline)
    }

    /// Set or clear `/Ff` bit 25 (comb) on a text field, preserving every
    /// other flag bit. Refuses an unknown field name.
    pub fn set_field_comb(&mut self, name: &str, comb: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 24, comb)
    }

    /// Set or clear one `/Ff` bit on the field's own dictionary.
    pub(crate) fn set_field_flag(&mut self, name: &str, mask: i64, set: bool) -> Result<()> {
        let fields = crate::forms::fields(&self.base)?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        // Read the current overlay flags, not the base field's inherited ones:
        // a second flag edit must preserve the first edit's bit.
        let current = match dict.get(b"Ff").cloned() {
            Some(value) => self
                .resolve(Some(&value))?
                .and_then(|value| value.as_integer())
                .unwrap_or(field.flags),
            None => field.flags,
        };
        let flags = if set { current | mask } else { current & !mask };
        dict.insert("Ff", Object::Integer(flags));
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set a button field's state by fully-qualified name (12.7.4).
    ///
    /// Writes `/V` as the state name and `/AS` on each widget whose
    /// `/AP /N` carries that state, so the widget renders the chosen state
    /// with no regeneration: the appearances are authored by the document,
    /// and choosing a state is choosing a name. `/NeedAppearances` is left
    /// alone — a button fill does not need it, because the appearances are
    /// already correct.
    ///
    /// Refusals, each naming the field: an unknown name, a read-only field, a
    /// field that is not a button, a state the `/AP` does not carry, and a
    /// signature field. Other widgets of a button group that carry `/Off`
    /// are cleared to `/Off` when a state is chosen.
    pub fn set_button(&mut self, name: &str, state: &str) -> Result<()> {
        crate::caps::check_text(state)?;
        let fields = crate::forms::fields(&self.base)?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        match field.kind {
            crate::forms::FieldKind::Button => {}
            crate::forms::FieldKind::Signature => {
                return Err(Error::form(format!(
                    "field `{name}` is a signature and cannot be filled"
                )));
            }
            _ => {
                return Err(Error::form(format!(
                    "field `{name}` is not a button; use set_text"
                )));
            }
        }
        let field = self.overlay_field(field)?;
        if field.is_read_only() {
            return Err(Error::form(format!("field `{name}` is read-only")));
        }
        let mut updates = Vec::new();
        let mut carried = false;
        for widget in &field.widgets {
            let Some(widget_id) = widget.id else {
                continue;
            };
            let Some(states) = self.ap_states(widget_id)? else {
                continue;
            };
            if states
                .iter()
                .any(|(state_name, _)| state_name.as_slice() == state.as_bytes())
            {
                carried = true;
                if self.get_object(widget_id)?.as_dict().is_none() {
                    return Err(Error::form(format!(
                        "widget of `{name}` is not a dictionary"
                    )));
                }
                updates.push((widget_id, state));
            } else if states
                .iter()
                .any(|(state_name, _)| state_name.as_slice() == b"Off")
            {
                updates.push((widget_id, "Off"));
            }
        }
        if !carried {
            return Err(Error::form(format!(
                "the /AP of field `{name}` does not carry a state named `{state}`"
            )));
        }
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        dict.insert("V", Object::name(state));
        self.set_object(id, Object::Dictionary(dict));
        for (widget_id, widget_state) in updates {
            let mut widget_dict = self
                .get_object(widget_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form(format!("widget of `{name}` is not a dictionary")))?;
            widget_dict.insert("AS", Object::name(widget_state));
            self.set_object(widget_id, Object::Dictionary(widget_dict));
        }
        Ok(())
    }

    /// The state names a widget's `/AP /N` dictionary carries, resolved.
    #[allow(clippy::type_complexity)]
    fn ap_states(&self, widget_id: ObjectId) -> Result<Option<Vec<(Vec<u8>, Object)>>> {
        let dict = match self.get_object(widget_id)?.as_dict().cloned() {
            Some(dict) => dict,
            None => return Ok(None),
        };
        let Some(ap) = dict.get(b"AP") else {
            return Ok(None);
        };
        let Object::Dictionary(ap) = self
            .resolve(Some(ap))?
            .ok_or_else(|| Error::malformed("a widget's /AP is null"))?
        else {
            return Ok(None);
        };
        let Some(normal) = ap.get(b"N") else {
            return Ok(None);
        };
        match self.resolve(Some(normal))? {
            Some(Object::Dictionary(states)) => {
                if states.entries().len() > 4096 {
                    return Err(Error::TooMany {
                        what: "an /AP /N state dictionary's entries",
                        limit: 4096,
                    });
                }
                let mut out = Vec::with_capacity(states.entries().len());
                for (key, value) in states.entries() {
                    if key.len() > crate::caps::MAX_TEXT_BYTES {
                        return Err(Error::TooMany {
                            what: "a widget appearance state name",
                            limit: crate::caps::MAX_TEXT_BYTES,
                        });
                    }
                    out.push((key.clone(), value.clone()));
                }
                Ok(Some(out))
            }
            // A single stream has no states; there is nothing to choose.
            Some(_) => Ok(None),
            None => Ok(None),
        }
    }

    /// Set or clear `/AcroForm /NeedAppearances` (12.7.2).
    pub(crate) fn set_need_appearances(&mut self, value: bool) -> Result<()> {
        let acro_id = self.acro_form_id()?;
        let mut dict = self
            .get_object(acro_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("/AcroForm is not a dictionary"))?;
        dict.insert("NeedAppearances", Object::Boolean(value));
        self.set_object(acro_id, Object::Dictionary(dict));
        Ok(())
    }

    /// The `/AcroForm` dictionary's object id, through the catalog.
    pub(crate) fn acro_form_id(&self) -> Result<ObjectId> {
        let catalog = self.get_object(self.root_id()?)?;
        match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
            Some(Object::Reference(id)) => Ok(*id),
            _ => Err(Error::malformed(
                "the catalog's /AcroForm must be an indirect reference to fill a form",
            )),
        }
    }

    /// The page tree node's id, reached through the catalog.
    pub(crate) fn pages_id(&self) -> Result<ObjectId> {
        let catalog = match self.get_object(self.root_id()?)? {
            Object::Dictionary(dict) => dict,
            _ => return Err(Error::malformed("catalog /Root is not a dictionary")),
        };
        match catalog.get(b"Pages") {
            Some(Object::Reference(id)) => Ok(*id),
            _ => Err(Error::malformed(
                "the catalog's /Pages must be an indirect reference to edit it",
            )),
        }
    }
}

impl ObjectSource for MutableDocument {
    fn get_object(&self, id: ObjectId) -> Result<Object> {
        MutableDocument::get_object(self, id)
    }

    fn with_object<R>(&self, id: ObjectId, f: impl FnOnce(&Object) -> Result<R>) -> Result<R> {
        if self.deleted.contains(&id.number) {
            return Err(Error::malformed("object was deleted by an edit"));
        }
        match self.changes.get(&id) {
            Some(object) => f(object),
            None => ObjectSource::with_object(&self.base, id, f),
        }
    }

    fn node_summary(&self, id: ObjectId) -> Result<crate::page::walk::NodeSummary> {
        if self.deleted.contains(&id.number) {
            return Err(Error::malformed("object was deleted by an edit"));
        }
        match self.changes.get(&id) {
            Some(object) => crate::page::walk::summarize_object(object),
            None => ObjectSource::node_summary(&self.base, id),
        }
    }

    fn canonical_id(&self, id: ObjectId) -> ObjectId {
        self.base.canonical_id(id)
    }

    fn page_limit(&self) -> usize {
        self.base.page_limit()
    }

    fn root_id(&self) -> Result<ObjectId> {
        ObjectSource::root_id(&self.base)
    }
}

impl core::fmt::Display for MutableDocument {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            formatter,
            "{} changed, {} deleted",
            self.changes.len(),
            self.deleted.len()
        )
    }
}

/// Sixteen bytes derived from what this save appended, for `/ID`'s second
/// string: two FNV-1a passes with different seeds. Deterministic on purpose, so
/// the same edit saved twice produces the same file.
pub(crate) fn fingerprint(data: &[u8]) -> [u8; 16] {
    let mut out = [0u8; 16];
    for (half, seed) in [0xcbf2_9ce4_8422_2325_u64, 0x9e37_79b9_7f4a_7c15]
        .into_iter()
        .enumerate()
    {
        let mut hash = seed;
        for byte in data {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        out[half * 8..half * 8 + 8].copy_from_slice(&hash.to_be_bytes());
    }
    out
}
