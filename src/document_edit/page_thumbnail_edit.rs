//! Page `/Thumb` thumbnail authoring (§12.3.4).

use crate::edit::MutableDocument;
use crate::error::Result;
use crate::object::Object;
use crate::page_thumbnail::thumbnail_stream;

impl MutableDocument {
    /// Attach or replace page `index`'s `/Thumb` thumbnail image.
    ///
    /// `rgb` holds exactly `width × height × 3` 8-bit `/DeviceRGB` samples and
    /// is written as a Flate-compressed image stream referenced by `/Thumb`.
    /// Zero or over-65535 dimensions, a mismatched byte length, an
    /// out-of-range page, a direct page and object-number exhaustion are
    /// refused, leaving the overlay unchanged.
    pub fn set_page_thumbnail(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        rgb: &[u8],
    ) -> Result<()> {
        let stream = thumbnail_stream(width, height, rgb)?;
        self.atomic(|edit| {
            let (page_id, mut page) = edit.editable_page(index)?;
            let stream_id = edit.try_add_object(Object::Stream(stream))?;
            page.insert("Thumb", Object::Reference(stream_id));
            edit.set_object(page_id, Object::Dictionary(page));
            Ok(())
        })
    }

    /// Remove page `index`'s `/Thumb` thumbnail image, if present.
    ///
    /// An absent entry is a no-op; an out-of-range or direct page is refused.
    pub fn clear_page_thumbnail(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"Thumb").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }
}
