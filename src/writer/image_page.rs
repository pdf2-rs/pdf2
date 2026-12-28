//! Image pages for [`DocumentBuilder`].

use crate::error::Result;
use crate::image_page::{self, ImagePage};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Append a page carrying one image.
    ///
    /// `media_box` is the page box in points. RGB8 and Gray8 samples are
    /// Flate-compressed into the page's `/Image` XObject; encoded JPEG bytes
    /// are embedded unchanged with `/DCTDecode` and their caller-supplied
    /// dimensions. `image.placement` gives the rectangle in page user space
    /// the image is painted into; `None` fills `media_box`.
    ///
    /// Returns the new page's object number. Invalid boxes or coordinates,
    /// zero or over-65535 dimensions, an RGB8/Gray8 length that is not
    /// `width × height × 3` or `width × height`, or empty JPEG bytes are
    /// refused before the builder is changed.
    pub fn add_image_page(&mut self, media_box: Rect, image: &ImagePage<'_>) -> Result<u32> {
        image_page::validate(media_box, image)?;
        let image_number = self.add_object(Object::Stream(image_page::stream(image)));
        let resources = image_page::resources(ObjectId::new(image_number, 0));
        let content = image_page::content(image_page::placement(media_box, image));
        Ok(self.add_page_with_resources(media_box, content, resources))
    }
}
