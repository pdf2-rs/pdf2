//! Page-level XMP metadata authoring (§14.3.2).

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use alloc::vec::Vec;

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Attach an XMP metadata packet to page `index` (§14.3.2).
    ///
    /// The packet becomes a `/Type /Metadata /Subtype /XML` stream referenced
    /// by the page; packets over the reader limit or an out-of-range page are
    /// refused before the page changes.
    pub fn set_page_metadata(&mut self, index: usize, xmp: impl Into<Vec<u8>>) -> Result<()> {
        let xmp = xmp.into();
        if xmp.len() > crate::metadata::MAX_XMP_BYTES {
            return Err(Error::TooMany {
                what: "XMP metadata bytes",
                limit: crate::metadata::MAX_XMP_BYTES,
            });
        }
        if index >= self.page_object_ids()?.len() {
            return Err(Error::malformed("page index is past the last page"));
        }
        let mut stream = Dictionary::new();
        stream.insert("Type", Object::name("Metadata"));
        stream.insert("Subtype", Object::name("XML"));
        let number = self.add_object(Object::Stream(Stream::new(stream, xmp)));
        self.page_dictionary_mut(index)?
            .insert("Metadata", Object::reference(ObjectId::new(number, 0)));
        Ok(())
    }

    /// Remove page `index`'s `/Metadata` entry, if present.
    pub fn clear_page_metadata(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"Metadata");
        Ok(())
    }
}
