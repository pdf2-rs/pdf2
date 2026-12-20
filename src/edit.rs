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
use crate::date::PdfDate;
use crate::document::{Document, ObjectSource, XrefEntry};
use crate::error::{Error, Result};
use crate::info::DocumentInfo;
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};
use crate::page::Page;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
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
    info: Option<ObjectId>,
}
impl MutableDocument {
    /// Overlay edits on an opened document.
    ///
    /// New object numbers start at the base's `/Size`, which is one past the
    /// highest number the file used, and never reuse one: a saved file grows
    /// monotonically (§7.5.6).
    pub fn new(base: Document) -> Self {
        let size = match base.trailer().get(b"Size") {
            Some(Object::Integer(size)) if *size > 0 => *size as u32,
            _ => 1,
        };
        let highest = base
            .base_xref()
            .keys()
            .next_back()
            .map_or(0, |number| number + 1);
        Self {
            changes: BTreeMap::new(),
            deleted: BTreeSet::new(),
            next_object: size.max(highest),
            info: None,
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
        self.deleted.remove(&id.number);
        self.next_object = self.next_object.max(id.number + 1);
        self.changes.insert(id, object);
    }
    /// Add an object under a fresh number and return its id.
    pub fn add_object(&mut self, object: Object) -> ObjectId {
        let id = ObjectId::new(self.next_object, 0);
        self.next_object += 1;
        self.changes.insert(id, object);
        id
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
        let stream_id = self.add_object(Object::Stream(Stream::new(stream_dict, xmp.to_vec())));
        catalog.insert("Metadata", Object::Reference(stream_id));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }
    /// Add an embedded file to the catalog's `/Names /EmbeddedFiles` tree
    /// (§7.11) through the incremental overlay.
    ///
    /// Refuses an empty name, a duplicate name and a document whose `/Names`
    /// entry is not a dictionary. Existing attachments are preserved in a
    /// sorted flat `/Names` array.
    pub fn attach_file(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
    ) -> Result<()> {
        if name.is_empty() {
            return Err(Error::malformed("an attachment name must not be empty"));
        }
        let root_id = match self.base.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let mut names = match catalog.get(b"Names") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
            },
            None => Dictionary::new(),
        };
        let mut entries = Vec::new();
        if let Some(tree) = names.get(b"EmbeddedFiles") {
            self.collect_embedded(tree, &mut entries, 0)?;
        }
        if entries.len() >= 4096 {
            return Err(Error::TooMany {
                what: "an /EmbeddedFiles name tree's entries",
                limit: 4096,
            });
        }
        if entries.iter().any(|(existing, _)| existing == name) {
            return Err(Error::malformed(
                "an attachment with that name already exists",
            ));
        }
        let mut stream_dict = Dictionary::new();
        stream_dict.insert("Type", Object::name("EmbeddedFile"));
        let stream_id = self.add_object(Object::Stream(Stream::new(stream_dict, data.to_vec())));
        let mut spec = Dictionary::new();
        spec.insert("Type", Object::name("Filespec"));
        let mut file_name = PdfString::literal(Vec::new());
        file_name.set_text_value(name);
        spec.insert("F", Object::String(file_name.clone()));
        spec.insert("UF", Object::String(file_name));
        if let Some(text) = description {
            let mut desc = PdfString::literal(Vec::new());
            desc.set_text_value(text);
            spec.insert("Desc", Object::String(desc));
        }
        let mut ef = Dictionary::new();
        ef.insert("F", Object::Reference(stream_id));
        spec.insert("EF", Object::Dictionary(ef));
        let spec_id = self.add_object(Object::Dictionary(spec));
        entries.push((String::from(name), spec_id));
        entries.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
        let mut pairs = Vec::with_capacity(entries.len() * 2);
        for (key, id) in entries {
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(&key);
            pairs.push(Object::String(string));
            pairs.push(Object::Reference(id));
        }
        let mut tree = Dictionary::new();
        tree.insert("Names", Object::Array(pairs));
        names.insert("EmbeddedFiles", Object::Dictionary(tree));
        catalog_names_update(self, root_id, names)?;
        Ok(())
    }
    pub(crate) fn collect_embedded(
        &self,
        value: &Object,
        entries: &mut Vec<(String, ObjectId)>,
        depth: usize,
    ) -> Result<()> {
        if depth > 64 {
            return Err(Error::malformed("an /EmbeddedFiles name tree is too deep"));
        }
        let node = match value {
            Object::Reference(id) => self.get_object(*id)?,
            other => self.resolve(Some(other))?.unwrap_or(Object::Null),
        };
        let Some(Object::Dictionary(dict)) = Some(node) else {
            return Ok(());
        };
        if let Some(names) = dict.get(b"Names") {
            let items = match names {
                Object::Array(items) => items.clone(),
                Object::Reference(id) => match self.get_object(*id)? {
                    Object::Array(items) => items,
                    _ => return Err(Error::malformed("/Names must be an array")),
                },
                _ => return Err(Error::malformed("/Names must be an array")),
            };
            for pair in items.chunks(2) {
                if let [key, value] = pair {
                    let Object::String(key) = key else { continue };
                    let Some(id) = value.as_reference() else {
                        continue;
                    };
                    if entries.len() >= 4096 {
                        return Err(Error::TooMany {
                            what: "an /EmbeddedFiles name tree's entries",
                            limit: 4096,
                        });
                    }
                    entries.push((crate::caps::text(key)?, id));
                }
            }
        }
        if let Some(kids) = dict.get(b"Kids") {
            let kids = match kids {
                Object::Array(items) => {
                    if items.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "an /EmbeddedFiles name tree's children",
                            limit: 4096,
                        });
                    }
                    items.clone()
                }
                _ => Vec::new(),
            };
            for kid in kids {
                self.collect_embedded(&kid, entries, depth + 1)?;
            }
        }
        Ok(())
    }
    /// Write the trailer's `/Info` dictionary (§14.3.3) through the overlay.
    ///
    /// Only present fields are written; `/CreationDate` and `/ModDate` are
    /// validated with [`PdfDate::parse`] before being stored. The new `/Info`
    /// reference is carried by the incremental trailer and replaces any base
    /// `/Info` on reopen.
    pub fn set_info_fields(&mut self, info: &DocumentInfo) -> Result<()> {
        let mut dict = Dictionary::new();
        let mut put = |key: &[u8], value: &Option<String>| -> Result<()> {
            if let Some(text) = value {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert(key.to_vec(), Object::String(string));
            }
            Ok(())
        };
        put(b"Title", &info.title)?;
        put(b"Author", &info.author)?;
        put(b"Subject", &info.subject)?;
        put(b"Keywords", &info.keywords)?;
        put(b"Creator", &info.creator)?;
        put(b"Producer", &info.producer)?;
        for (key, value) in [
            (b"CreationDate".as_slice(), &info.creation_date),
            (b"ModDate".as_slice(), &info.modification_date),
        ] {
            if let Some(text) = value {
                PdfDate::parse(text)?;
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert(key.to_vec(), Object::String(string));
            }
        }
        let id = self.add_object(Object::Dictionary(dict));
        self.info = Some(id);
        Ok(())
    }
    /// Delete an object.
    ///
    /// An object this edit added is dropped outright; one the base holds becomes
    /// an `f` row in the appended section, which is how a deletion is expressed
    /// without touching the original bytes.
    pub fn delete_object(&mut self, id: ObjectId) {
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
    /// inherited box. A page whose dictionary is direct or an index past the
    /// last page is refused.
    pub fn set_page_media_box(&mut self, index: usize, rect: crate::Rect) -> Result<()> {
        self.write_page_box(index, b"MediaBox", rect)
    }
    /// Set a page's `/CropBox` to `rect` (7.7.3.3).
    ///
    /// The box is written as four numbers on the page object, overriding an
    /// inherited box. A page whose dictionary is direct or an index past the
    /// last page is refused.
    pub fn set_page_crop_box(&mut self, index: usize, rect: crate::Rect) -> Result<()> {
        self.write_page_box(index, b"CropBox", rect)
    }
    /// Set a page's `/TrimBox` to `rect` (7.7.3.3).
    ///
    /// Written as four numbers on the page object, overriding any inherited
    /// value; a direct page or out-of-range index is refused.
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
        let content_id = self.add_object(Object::Stream(Stream::new(content_dict, content)));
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
        let page_id = self.add_object(Object::Dictionary(page));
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
            while end + 1 < numbers.len() && numbers[end + 1] == numbers[end] + 1 {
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
            if key == b"Prev" {
                continue;
            }
            trailer.insert(key.to_vec(), value.clone());
        }
        let highest = self
            .changes
            .keys()
            .map(|id| id.number + 1)
            .max()
            .unwrap_or(0);
        let size = match self.base.trailer().get(b"Size") {
            Some(Object::Integer(size)) => (*size as u32).max(self.next_object),
            _ => self.next_object,
        }
        .max(highest);
        trailer.insert("Size", Object::Integer(size as i64));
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

    /// Set a text field's value (`/V`) by fully-qualified name (12.7.4).
    ///
    /// The value is written as a PDF string through the encoding rule of
    /// [`PdfString::set_text_value`]: PDFDocEncoding when every character has
    /// a byte for it, UTF-16BE behind a `FE FF` BOM otherwise. For a
    /// single-line `Tx` field whose inherited `/DA` and `/AcroForm /DR /Font`
    /// resolve, a Form XObject appearance carrying the new value is written to
    /// each widget's `/AP /N` and `/NeedAppearances` is left off: the saved
    /// file draws the value without viewer regeneration (12.5.5, 12.7.2).
    ///
    /// `need_appearances` controls the hand-off when the appearance cannot be
    /// regenerated (choice, multi-line, comb, no `/DA`, or no `/DR` font):
    /// `None` falls back to setting `/AcroForm /NeedAppearances true`,
    /// `Some(true)` skips regeneration and sets the flag, and `Some(false)`
    /// refuses with an error naming the field. When regeneration succeeds,
    /// an existing `/NeedAppearances true` is cleared.
    ///
    /// Refusals, each naming the field: an unknown name, a field that is not
    /// text or choice (`set_text` on a button), and a signature field, which
    /// cannot be filled.
    pub fn set_text(
        &mut self,
        name: &str,
        value: &str,
        need_appearances: Option<bool>,
    ) -> Result<()> {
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
        let regenerate = need_appearances != Some(true);
        let regenerated = if regenerate {
            self.regenerate_text_appearance(field, value)?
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
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(value);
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

    /// Write a generated `/AP /N` Form XObject on every widget of a text or
    /// choice field whose inherited `/DA` and `/DR` font resolve.
    ///
    /// A single-line text field is centred vertically; a multi-line field
    /// (`/Ff` bit 12) splits on newlines and wraps words to the widget width,
    /// laying lines out top-down with leading and per-line quadding; a comb
    /// field (`/Ff` bit 24 with `/MaxLen`) places up to `/MaxLen` characters
    /// centred in equal cells; a choice field draws the selected `/Opt`
    /// display string (or an editable combo's value). Returns `false` when the
    /// field shape is outside this capability — a non-text/choice field, a
    /// comb without `/MaxLen`, no `/DA`, an auto-sized font, no `/DR /Font`
    /// resource, no addressable widget or an unmatched non-editable choice —
    /// so the caller can apply the `/NeedAppearances` policy.
    fn regenerate_text_appearance(
        &mut self,
        field: &crate::forms::Field,
        value: &str,
    ) -> Result<bool> {
        const FF_MULTILINE: i64 = 1 << 12;
        const FF_COMB: i64 = 1 << 24;
        if !matches!(
            field.kind,
            crate::forms::FieldKind::Text | crate::forms::FieldKind::Choice
        ) {
            return Ok(false);
        }
        let comb = field.kind == crate::forms::FieldKind::Text && field.flags & FF_COMB != 0;
        let multiline =
            field.kind == crate::forms::FieldKind::Text && field.flags & FF_MULTILINE != 0;
        let max_len = if comb {
            match self.field_max_len(field)? {
                Some(max_len) => max_len,
                None => return Ok(false),
            }
        } else {
            0
        };
        let display = if field.kind == crate::forms::FieldKind::Choice {
            match self.choice_display(field, value)? {
                Some(display) => display,
                None => return Ok(false),
            }
        } else {
            String::from(value)
        };
        let Some(default_appearance) = field.default_appearance.as_deref() else {
            return Ok(false);
        };
        let Some((font_name, font_size)) = parse_default_appearance(default_appearance) else {
            return Ok(false);
        };
        if font_size <= 0.0 {
            return Ok(false);
        }
        let acro_id = match self.acro_form_id() {
            Ok(id) => id,
            Err(_) => return Ok(false),
        };
        let Some(acro) = self.get_object(acro_id)?.as_dict().cloned() else {
            return Ok(false);
        };
        let Some(dr_entry) = acro.get(b"DR") else {
            return Ok(false);
        };
        let Some(Object::Dictionary(resources)) = self.resolve(Some(dr_entry))? else {
            return Ok(false);
        };
        let Some(font_entry) = resources.get(b"Font") else {
            return Ok(false);
        };
        let Some(Object::Dictionary(fonts)) = self.resolve(Some(font_entry))? else {
            return Ok(false);
        };
        if !fonts.contains_key(font_name.as_bytes()) {
            return Ok(false);
        }
        let widgets: Vec<&crate::forms::Widget> = field
            .widgets
            .iter()
            .filter(|widget| {
                widget.id.is_some() && widget.rect.width() > 0.0 && widget.rect.height() > 0.0
            })
            .collect();
        if widgets.is_empty() {
            return Ok(false);
        }
        let mut text_string = PdfString::literal(Vec::new());
        text_string.set_text_value(value);
        let width_factor = if font_name.contains("Cour") {
            0.6
        } else if font_name.contains("Time") {
            0.45
        } else {
            0.5
        };
        for widget in widgets {
            let widget_id = widget.id.expect("filtered to ids");
            let width = widget.rect.width();
            let height = widget.rect.height();
            let mut placements: Vec<(f64, f64, String)> = Vec::new();
            if comb {
                let cell = width / max_len as f64;
                let char_width = font_size * width_factor;
                let y = ((height - font_size) / 2.0).max(2.0);
                for (index, ch) in display.chars().take(max_len).enumerate() {
                    let x = index as f64 * cell + ((cell - char_width) / 2.0).max(0.5);
                    placements.push((x, y, String::from(ch)));
                }
            } else if multiline {
                let usable = (width - 4.0).max(1.0);
                let char_width = (font_size * width_factor).max(0.1);
                let max_chars = ((usable / char_width) as usize).max(1);
                let leading = font_size * 1.2;
                for (index, line) in wrap_text(&display, max_chars).into_iter().enumerate() {
                    let y = height - 2.0 - font_size - index as f64 * leading;
                    if y < 0.0 {
                        break;
                    }
                    let line_width = char_width * line.chars().count() as f64;
                    let x = match field.quadding {
                        1 => ((width - line_width) / 2.0).max(2.0),
                        2 => (width - line_width - 2.0).max(2.0),
                        _ => 2.0,
                    };
                    placements.push((x, y, line));
                }
            } else {
                let text_width = font_size * width_factor * display.chars().count() as f64;
                let x = match field.quadding {
                    1 => ((width - text_width) / 2.0).max(2.0),
                    2 => (width - text_width - 2.0).max(2.0),
                    _ => 2.0,
                };
                let y = ((height - font_size) / 2.0).max(2.0);
                placements.push((x, y, display.clone()));
            }
            let mut content = Vec::new();
            content.extend_from_slice(b"/Tx BMC\nq\nBT\n");
            content.extend_from_slice(default_appearance.as_bytes());
            content.push(b'\n');
            for (x, y, text) in placements {
                if text.is_empty() {
                    continue;
                }
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(&text);
                content.extend_from_slice(format!("1 0 0 1 {x:.3} {y:.3} Tm\n").as_bytes());
                Object::String(string).write_to(&mut content);
                content.extend_from_slice(b" Tj\n");
            }
            content.extend_from_slice(b"ET\nQ\nEMC\n");
            let mut stream_dict = Dictionary::new();
            stream_dict.insert("Type", Object::name("XObject"));
            stream_dict.insert("Subtype", Object::name("Form"));
            stream_dict.insert("FormType", Object::Integer(1));
            stream_dict.insert(
                "BBox",
                Object::Array(vec![
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(width),
                    Object::Real(height),
                ]),
            );
            stream_dict.insert("Resources", Object::Dictionary(resources.clone()));
            stream_dict.insert("Length", Object::Integer(content.len() as i64));
            let stream_id = self.add_object(Object::Stream(Stream::new(stream_dict, content)));
            let mut widget_dict = self
                .get_object(widget_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form("a widget is not a dictionary"))?;
            let mut ap = match widget_dict.get(b"AP") {
                Some(Object::Dictionary(dict)) => dict.clone(),
                Some(reference) => match self.resolve(Some(reference))? {
                    Some(Object::Dictionary(dict)) => dict,
                    _ => Dictionary::new(),
                },
                None => Dictionary::new(),
            };
            ap.insert("N", Object::Reference(stream_id));
            widget_dict.insert("AP", Object::Dictionary(ap));
            self.set_object(widget_id, Object::Dictionary(widget_dict));
        }
        Ok(true)
    }

    /// The display text of a selected `/Opt` value for a choice field.
    ///
    /// `/Opt` entries are strings or `[export display]` arrays; the selected
    /// value is matched against the export or string and the display string is
    /// what the appearance draws. An editable combo (`/Ff` bit 17) with no
    /// matching option draws the value itself; other unmatched choices return
    /// `None` so the caller can use the `/NeedAppearances` hand-off.
    fn choice_display(
        &self,
        field: &crate::forms::Field,
        selected: &str,
    ) -> Result<Option<String>> {
        const FF_COMBO: i64 = 1 << 17;
        let Some(id) = field.write_id() else {
            return Ok(None);
        };
        let Some(dict) = self.get_object(id)?.as_dict().cloned() else {
            return Ok(None);
        };
        let Some(opt) = dict.get(b"Opt") else {
            return Ok((field.flags & FF_COMBO != 0).then(|| String::from(selected)));
        };
        let Some(resolved) = self.resolve(Some(opt))? else {
            return Ok(None);
        };
        let Object::Array(items) = resolved else {
            return Ok(None);
        };
        for item in items {
            let item = self.resolve(Some(&item))?.unwrap_or(Object::Null);
            match item {
                Object::String(string) => {
                    let text = crate::caps::text(&string)?;
                    if text == selected {
                        return Ok(Some(text));
                    }
                }
                Object::Array(parts) => {
                    let mut export = None;
                    let mut display = None;
                    for part in parts {
                        let part = self.resolve(Some(&part))?.unwrap_or(Object::Null);
                        if let Object::String(string) = part {
                            let text = crate::caps::text(&string)?;
                            if export.is_none() {
                                export = Some(text.clone());
                            }
                            display = Some(text);
                        }
                    }
                    if (export.as_deref() == Some(selected) || display.as_deref() == Some(selected))
                        && let Some(display) = display
                    {
                        return Ok(Some(display));
                    }
                }
                _ => {}
            }
        }
        if field.flags & FF_COMBO != 0 {
            Ok(Some(String::from(selected)))
        } else {
            Ok(None)
        }
    }

    /// A comb field's `/MaxLen` from the field or its first widget dictionary.
    fn field_max_len(&self, field: &crate::forms::Field) -> Result<Option<usize>> {
        let mut dictionaries = Vec::new();
        if let Some(id) = field.write_id()
            && let Some(dict) = self.get_object(id)?.as_dict()
        {
            dictionaries.push(dict.clone());
        }
        for widget in &field.widgets {
            dictionaries.push(widget.dict.clone());
        }
        for dict in dictionaries {
            if let Some(value) = dict.get(b"MaxLen").and_then(Object::as_integer)
                && let Ok(value) = usize::try_from(value)
                && value > 0
                && value <= 4096
            {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }

    /// Clear an existing `/AcroForm /NeedAppearances true` after regenerating
    /// the appearance; leaves an absent key absent.
    fn clear_need_appearances(&mut self) -> Result<()> {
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

    /// Set a field's default value (`/DV`) by fully-qualified name (12.7.4).
    ///
    /// Writes only `/DV`, leaving the current value `/V` and the field's
    /// appearance untouched, so a later viewer reset can restore the default.
    /// Text and choice fields encode the string through
    /// [`PdfString::set_text_value`]; button fields require a state carried by
    /// a widget's `/AP /N`. Refusals name the field: unknown name, signature
    /// field, an invalid button state, or an object without a dictionary.
    pub fn set_default(&mut self, name: &str, value: &str) -> Result<()> {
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
            crate::forms::FieldKind::Text | crate::forms::FieldKind::Choice => {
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
    /// Refusals, each naming the field: an unknown name, a field that is not
    /// a button, a state the `/AP` does not carry, and a signature field.
    pub fn set_button(&mut self, name: &str, state: &str) -> Result<()> {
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
        let mut updates = Vec::new();
        let mut carried = false;
        for widget in &field.widgets {
            let Some(widget_id) = widget.id else {
                continue;
            };
            let Some(states) = self.ap_states(widget_id)? else {
                continue;
            };
            if !states
                .iter()
                .any(|(state_name, _)| state_name.as_slice() == state.as_bytes())
            {
                continue;
            }
            carried = true;
            if self.get_object(widget_id)?.as_dict().is_none() {
                return Err(Error::form(format!(
                    "widget of `{name}` is not a dictionary"
                )));
            }
            updates.push(widget_id);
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
        for widget_id in updates {
            let mut widget_dict = self
                .get_object(widget_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form(format!("widget of `{name}` is not a dictionary")))?;
            widget_dict.insert("AS", Object::name(state));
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
                Ok(Some(states.entries().to_vec()))
            }
            // A single stream has no states; there is nothing to choose.
            Some(_) => Ok(None),
            None => Ok(None),
        }
    }

    /// Set or clear `/AcroForm /NeedAppearances` (12.7.2).
    fn set_need_appearances(&mut self, value: bool) -> Result<()> {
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
    fn acro_form_id(&self) -> Result<ObjectId> {
        let catalog = self.get_object(self.root_id()?)?;
        match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
            Some(Object::Reference(id)) => Ok(*id),
            _ => Err(Error::malformed(
                "the catalog's /AcroForm must be an indirect reference to fill a form",
            )),
        }
    }

    /// The page tree node's id, reached through the catalog.
    fn pages_id(&self) -> Result<ObjectId> {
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

    fn page_limit(&self) -> usize {
        self.base.page_limit()
    }

    fn root_id(&self) -> Result<ObjectId> {
        ObjectSource::root_id(&self.base)
    }
}

pub(crate) fn catalog_names_update(
    edit: &mut MutableDocument,
    root_id: ObjectId,
    names: Dictionary,
) -> Result<()> {
    let mut catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    catalog.insert("Names", Object::Dictionary(names));
    edit.set_object(root_id, Object::Dictionary(catalog));
    Ok(())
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

/// Wrap a multi-line field value into lines no longer than `max_chars`,
/// preserving explicit newlines and splitting words only when a single word
/// exceeds the width.
fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if max_chars == 0 {
        return lines;
    }
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let separator = usize::from(!current.is_empty());
            let need = current.chars().count() + separator + word.chars().count();
            if need <= max_chars {
                if separator == 1 {
                    current.push(' ');
                }
                current.push_str(word);
                continue;
            }
            if !current.is_empty() {
                lines.push(core::mem::take(&mut current));
            }
            let mut count = 0;
            for ch in word.chars() {
                if count == max_chars {
                    lines.push(core::mem::take(&mut current));
                    count = 0;
                }
                current.push(ch);
                count += 1;
            }
        }
        lines.push(current);
    }
    lines
}

/// Read the font resource name and size from a `/DA` default appearance
/// string (12.7.3.3): the first `<name> <size> Tf` triple.
fn parse_default_appearance(da: &str) -> Option<(String, f64)> {
    let tokens: Vec<&str> = da.split_whitespace().collect();
    for triple in tokens.windows(3) {
        if triple[2] == "Tf" {
            let name = triple[0].strip_prefix('/')?;
            let size = triple[1].parse::<f64>().ok()?;
            return Some((String::from(name), size));
        }
    }
    None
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
