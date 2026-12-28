//! Appending image pages to an opened document.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::image_page::{self, ImagePage};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page::Rect;
use crate::writer_support::rect_object;

impl MutableDocument {
    /// Append a page carrying one image to an opened document.
    ///
    /// `media_box` is the page box in points. This uses the same authoring as
    /// [`DocumentBuilder::add_image_page`](crate::DocumentBuilder::add_image_page):
    /// RGB8 and Gray8 samples are Flate-compressed into an `/Image` XObject,
    /// and encoded JPEG bytes are embedded unchanged with `/DCTDecode` and
    /// their caller-supplied dimensions. `image.placement` is the rectangle in
    /// page user space the image paints into; `None` fills `media_box`. The
    /// new page is appended to the existing page tree, leaving the base pages
    /// and catalog untouched; an incremental save encrypts the added objects
    /// when the base is encrypted.
    ///
    /// Returns the new page's object id. Invalid boxes or coordinates, zero or
    /// over-65535 dimensions, mismatched RGB8/Gray8 lengths, empty JPEG bytes,
    /// a page ceiling or an exhausted object space is refused before the edit
    /// changes.
    pub fn add_image_page(&mut self, media_box: Rect, image: &ImagePage<'_>) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_image_page_inner(media_box, image))
    }

    fn add_image_page_inner(&mut self, media_box: Rect, image: &ImagePage<'_>) -> Result<ObjectId> {
        image_page::validate(media_box, image)?;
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
        let image_id = self.try_add_object(Object::Stream(image_page::stream(image)))?;
        let content = image_page::content(image_page::placement(media_box, image));
        let mut content_dict = Dictionary::new();
        content_dict.insert("Length", Object::Integer(content.len() as i64));
        let content_id = self.try_add_object(Object::Stream(Stream::new(content_dict, content)))?;
        let mut page = Dictionary::new();
        page.insert("Type", Object::name("Page"));
        page.insert("Parent", Object::reference(pages_id));
        page.insert("MediaBox", rect_object(media_box));
        page.insert(
            "Resources",
            Object::Dictionary(image_page::resources(image_id)),
        );
        page.insert("Contents", Object::reference(content_id));
        let page_id = self.try_add_object(Object::Dictionary(page))?;
        kids.push(Object::reference(page_id));
        pages.insert("Kids", Object::Array(kids));
        pages.insert("Count", Object::Integer((count + 1) as i64));
        self.set_object(pages_id, Object::Dictionary(pages));
        Ok(page_id)
    }
}
