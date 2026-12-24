//! Importing existing pages into a new PDF 2.0 document (§7.7.3).
//!
//! [`DocumentBuilder`] can assemble a clean document from pages of opened
//! documents: each page's content, resources, annotations and the indirect
//! object graph they reach are copied under fresh object numbers with every
//! internal reference remapped, exactly as the editing overlay's
//! [`MutableDocument::import_pages`](crate::MutableDocument::import_pages)
//! does. Every refusal leaves the builder unchanged.

use alloc::vec::Vec;

use crate::document::{DEFAULT_PAGE_LIMIT, Document};
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page_import::{ImportSink, PageImporter, validate_import_pages};
use crate::writer::DocumentBuilder;

impl ImportSink for DocumentBuilder {
    fn reserve_import_object(&mut self, object: Object) -> Result<ObjectId> {
        if self.next_number == u32::MAX {
            return Err(Error::TooMany {
                what: "object numbers",
                limit: u32::MAX as usize,
            });
        }
        let number = self.add_object(object);
        Ok(ObjectId::new(number, 0))
    }

    fn store_import_object(&mut self, id: ObjectId, object: Object) -> Result<()> {
        self.objects.insert(id.number, object);
        Ok(())
    }
}

impl DocumentBuilder {
    /// Append a copy of page `index` from `source` to this document.
    ///
    /// The copy keeps the source page's content, resources, annotations and
    /// every indirect object they reach, with internal references remapped to
    /// fresh object numbers and inherited boxes, rotation and resources
    /// materialised. The source page must be indirect. Any failure, including
    /// exceeding the reader's default page limit, leaves the builder
    /// unchanged. Returns the new page's object number.
    pub fn import_page(&mut self, source: &Document, index: usize) -> Result<u32> {
        let mut numbers = self.import_pages(source, &[index])?;
        numbers
            .pop()
            .ok_or_else(|| Error::malformed("page import produced no page"))
    }

    /// Append copies of the selected `pages` from `source` in the given order.
    ///
    /// One object map is shared across the call, so a resource referenced by
    /// several imported pages is copied once. Every index must name an
    /// indirect source page, no index may repeat, and the resulting document
    /// must stay within the reader's default page limit
    /// ([`DEFAULT_PAGE_LIMIT`]). An empty list imports nothing and returns an
    /// empty list. Any refusal leaves the builder unchanged. Returns the new
    /// pages' object numbers in import order.
    pub fn import_pages(&mut self, source: &Document, pages: &[usize]) -> Result<Vec<u32>> {
        let mut trial = self.clone();
        let numbers = trial.import_pages_in_place(source, pages)?;
        *self = trial;
        Ok(numbers)
    }

    fn import_pages_in_place(&mut self, source: &Document, pages: &[usize]) -> Result<Vec<u32>> {
        if pages.is_empty() {
            return Ok(Vec::new());
        }
        validate_import_pages(source, pages)?;
        let current = self.page_count();
        if pages.len() > DEFAULT_PAGE_LIMIT.saturating_sub(current) {
            return Err(Error::TooMany {
                what: "the page tree",
                limit: DEFAULT_PAGE_LIMIT,
            });
        }
        let parent = ObjectId::new(self.pages, 0);
        let mut importer = PageImporter::new(source);
        let mut numbers = Vec::with_capacity(pages.len());
        for &index in pages {
            let id = importer.copy_page(self, index, parent)?;
            numbers.push(id.number);
        }
        let mut node = match self.objects.get(&self.pages) {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => return Err(Error::malformed("the page tree node is not a dictionary")),
        };
        let mut kids = match node.get(b"Kids") {
            Some(Object::Array(items)) => items.clone(),
            _ => Vec::new(),
        };
        kids.extend(
            numbers
                .iter()
                .map(|number| Object::Reference(ObjectId::new(*number, 0))),
        );
        node.insert("Kids", Object::Array(kids));
        node.insert("Count", Object::Integer((current + numbers.len()) as i64));
        self.objects.insert(self.pages, Object::Dictionary(node));
        Ok(numbers)
    }

    /// Build a new document containing only the selected pages of `source`.
    ///
    /// The result is a clean PDF 2.0 document: the source's catalog,
    /// bookmarks, destinations and page labels are not copied, while each
    /// selected page's content, resources, annotations and referenced objects
    /// are. Refuses an empty selection, repeated or out-of-range page indexes
    /// and direct source pages.
    pub fn extract_pages(source: &Document, pages: &[usize]) -> Result<DocumentBuilder> {
        if pages.is_empty() {
            return Err(Error::malformed("page extraction needs at least one page"));
        }
        let mut builder = DocumentBuilder::new();
        builder.import_pages(source, pages)?;
        Ok(builder)
    }

    /// Build a new document by appending every page of each source, in order.
    ///
    /// Each source is imported in turn with its own shared object map; the
    /// result is a clean PDF 2.0 document. Refuses a page limit, direct source
    /// page or unreadable source page without changing any source.
    pub fn merge_documents(sources: &[&Document]) -> Result<DocumentBuilder> {
        let mut builder = DocumentBuilder::new();
        for source in sources {
            let count = source.page_count()?;
            let pages: Vec<usize> = (0..count).collect();
            builder.import_pages(source, &pages)?;
        }
        Ok(builder)
    }
}
