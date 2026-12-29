//! Page `/Thumb` thumbnail authoring on [`DocumentBuilder`] (§12.3.4).

use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page_thumbnail::thumbnail_stream;

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Attach or replace page `index`'s `/Thumb` thumbnail image.
    ///
    /// `rgb` holds exactly `width × height × 3` 8-bit `/DeviceRGB` samples and
    /// is written as a Flate-compressed image stream. Zero or over-65535
    /// dimensions, a mismatched byte length and an out-of-range page are
    /// refused before any object is added.
    pub fn set_page_thumbnail(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        rgb: &[u8],
    ) -> Result<()> {
        let stream = thumbnail_stream(width, height, rgb)?;
        if index >= self.page_object_ids()?.len() {
            return Err(Error::malformed("page index is past the last page"));
        }
        let number = self.add_object(Object::Stream(stream));
        self.page_dictionary_mut(index)?
            .insert("Thumb", Object::reference(ObjectId::new(number, 0)));
        Ok(())
    }

    /// Remove page `index`'s `/Thumb` thumbnail image, if present.
    pub fn clear_page_thumbnail(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"Thumb");
        Ok(())
    }
}
