//! Page-level XMP metadata authoring (§14.3.2).

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, Stream};

impl MutableDocument {
    /// Attach an XMP metadata packet to page `index` (§14.3.2).
    ///
    /// The packet becomes a fresh `/Type /Metadata /Subtype /XML` stream
    /// referenced by the page dictionary; packets over the reader limit and
    /// out-of-range or direct pages are refused.
    pub fn set_page_metadata(&mut self, index: usize, xmp: &[u8]) -> Result<()> {
        if xmp.len() > crate::metadata::MAX_XMP_BYTES {
            return Err(Error::TooMany {
                what: "XMP metadata bytes",
                limit: crate::metadata::MAX_XMP_BYTES,
            });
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
        let mut stream = Dictionary::new();
        stream.insert("Type", Object::name("Metadata"));
        stream.insert("Subtype", Object::name("XML"));
        let id = self.try_add_object(Object::Stream(Stream::new(stream, xmp.to_vec())))?;
        dict.insert("Metadata", Object::Reference(id));
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove page `index`'s `/Metadata` entry.
    pub fn clear_page_metadata(&mut self, index: usize) -> Result<()> {
        let page = self.page(index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let Some(mut dict) = self.get_object(page_id)?.as_dict().cloned() else {
            return Err(Error::malformed("the page object is not a dictionary"));
        };
        if dict.remove(b"Metadata").is_some() {
            self.set_object(page_id, Object::Dictionary(dict));
        }
        Ok(())
    }
}
