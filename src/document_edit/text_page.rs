//! Appending Unicode text pages to an opened document.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page::Rect;
use crate::unicode_font::{TextLine, build_text_page, validate_text_page};
use crate::writer_support::rect_object;

impl MutableDocument {
    /// Append a page carrying Unicode text lines to an opened document.
    ///
    /// `media_box` is the page box in points. This uses the same authoring as
    /// [`DocumentBuilder::add_text_page`](crate::DocumentBuilder::add_text_page):
    /// WinAnsi-only lines draw with the built-in Helvetica face, while lines
    /// outside WinAnsi are shaped and drawn with generated Type 3 fonts from
    /// the bundled GNU Unifont table and carry `/ActualText` so extraction
    /// returns the logical text. The new page is appended to the existing page
    /// tree, leaving the base pages and catalog untouched; an incremental save
    /// encrypts the added objects when the base is encrypted.
    ///
    /// Returns the new page's object id. Invalid coordinates, a non-positive
    /// font size, text over the reader's text limit, an emoji modifier
    /// sequence, a page ceiling or an exhausted object space is refused before
    /// the edit changes.
    pub fn add_text_page(&mut self, media_box: Rect, lines: &[TextLine]) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_text_page_inner(media_box, lines))
    }

    fn add_text_page_inner(&mut self, media_box: Rect, lines: &[TextLine]) -> Result<ObjectId> {
        validate_text_page(media_box, lines)?;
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
        let mut kids = match pages.get(b"Kids") {
            Some(Object::Array(items)) => items.clone(),
            Some(kids) => match self.resolve(Some(kids))?.unwrap_or(Object::Null) {
                Object::Array(items) => items,
                _ => return Err(Error::malformed("/Kids must be an array")),
            },
            None => return Err(Error::malformed("the page tree node has no /Kids")),
        };
        let (content, resources) = build_text_page(self, lines)?;
        let mut content_dict = Dictionary::new();
        content_dict.insert("Length", Object::Integer(content.len() as i64));
        let content_id = self.try_add_object(Object::Stream(Stream::new(content_dict, content)))?;
        let mut page = Dictionary::new();
        page.insert("Type", Object::name("Page"));
        page.insert("Parent", Object::reference(pages_id));
        page.insert("MediaBox", rect_object(media_box));
        page.insert("Resources", Object::Dictionary(resources));
        page.insert("Contents", Object::reference(content_id));
        let page_id = self.try_add_object(Object::Dictionary(page))?;
        kids.push(Object::reference(page_id));
        pages.insert("Kids", Object::Array(kids));
        pages.insert("Count", Object::Integer((count + 1) as i64));
        self.set_object(pages_id, Object::Dictionary(pages));
        Ok(page_id)
    }
}
