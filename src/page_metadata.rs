//! Page-level XMP metadata streams (§14.3.2, Table 30 `/Metadata`).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::metadata::{MetadataExtras, XmpMetadata};
use crate::object::Object;

impl Document {
    /// The decoded XMP metadata packet attached to page `index`, if any.
    ///
    /// A page whose `/Metadata` is not a stream and a packet over the
    /// bounded XMP reader limit are refused.
    pub fn page_metadata(&self, index: usize) -> Result<Option<Vec<u8>>> {
        let page = self
            .pages()?
            .into_iter()
            .nth(index)
            .ok_or_else(|| Error::malformed("page index is past the last page"))?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no /Metadata to read"))?;
        let Some(metadata) = self
            .get_object(id)?
            .as_dict()
            .and_then(|dict| dict.get(b"Metadata").cloned())
        else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(&metadata))? {
            Some(Object::Stream(stream)) => Ok(Some(
                self.decode_stream_with_limit(&stream, crate::metadata::MAX_XMP_BYTES)?,
            )),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("page /Metadata must be a stream")),
        }
    }

    /// The structured metadata fields parsed from page `index`'s XMP packet.
    ///
    /// `None` when the page has no `/Metadata` stream; a malformed packet, a
    /// packet over [`crate::metadata::MAX_XMP_BYTES`] and a field over the text
    /// cap are refused like [`Document::metadata_fields`].
    pub fn page_metadata_fields(&self, index: usize) -> Result<Option<XmpMetadata>> {
        let Some(packet) = self.page_metadata(index)? else {
            return Ok(None);
        };
        crate::metadata::parse(&packet).map(Some)
    }

    /// The `dc:subject` keywords and `dc:language` read from page `index`'s
    /// XMP packet; `None` when the page has no `/Metadata` stream.
    pub fn page_metadata_extras(&self, index: usize) -> Result<Option<MetadataExtras>> {
        let Some(packet) = self.page_metadata(index)? else {
            return Ok(None);
        };
        crate::metadata::parse_extras(&packet).map(Some)
    }
}
