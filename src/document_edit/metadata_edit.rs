//! Structured XMP metadata writes through the incremental overlay.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::metadata::{self, MAX_XMP_BYTES, MetadataExtras, MetadataFields};
use crate::object::Object;
use alloc::vec::Vec;

impl MutableDocument {
    /// Write the structured XMP metadata fields (§14.3.2).
    ///
    /// Builds a new XMP packet carrying the present fields (`None` omits a
    /// property; an empty `Some("")` is refused), escapes XML special
    /// characters and replaces the catalog `/Metadata` stream. Any PDF/A
    /// identification already present in the current packet (`pdfaid:part`,
    /// `pdfaid:conformance`) is carried over so editing descriptive fields
    /// does not strip a file's PDF/A identity. Other properties in the old
    /// packet are not preserved; read [`Document::metadata_fields`] first if
    /// they matter, or use [`MutableDocument::set_metadata`] for a raw packet.
    ///
    /// [`Document::metadata_fields`]: crate::Document::metadata_fields
    pub fn set_metadata_fields(&mut self, fields: &MetadataFields) -> Result<()> {
        let extras = self.base().metadata_extras()?.unwrap_or_default();
        self.set_metadata_with_extras(fields, &extras)
    }

    /// Write the structured XMP fields together with `dc:subject` keywords
    /// and `dc:language` (§14.3.2), replacing the catalog `/Metadata` stream.
    ///
    /// Like [`set_metadata_fields`](Self::set_metadata_fields), and writes
    /// `extras.keywords` as an `rdf:Bag` and `extras.language` as a
    /// single-entry `dc:language` bag; empty keywords are refused. Any PDF/A
    /// identification in the current packet is carried over.
    pub fn set_metadata_with_extras(
        &mut self,
        fields: &MetadataFields,
        extras: &MetadataExtras,
    ) -> Result<()> {
        let existing = self.current_metadata_packet()?;
        let (part, conformance) = match existing.as_deref() {
            Some(packet) => {
                if packet.len() > MAX_XMP_BYTES {
                    return Err(Error::TooMany {
                        what: "XMP metadata bytes",
                        limit: MAX_XMP_BYTES,
                    });
                }
                metadata::pdfa_identification(packet)
            }
            None => (None, None),
        };
        let packet = metadata::render(fields, extras, part.as_deref(), conformance.as_deref())?;
        self.set_metadata(&packet)
    }

    /// Replace only the `dc:subject` keywords and `dc:language` entries while
    /// keeping the document's other modeled XMP fields and PDF/A identity.
    pub fn set_metadata_extras(&mut self, extras: &MetadataExtras) -> Result<()> {
        let fields = self.base().metadata_fields()?.unwrap_or_default();
        self.set_metadata_with_extras(&fields, extras)
    }

    /// The current catalog metadata packet through the overlay, when one is
    /// reachable.
    fn current_metadata_packet(&self) -> Result<Option<Vec<u8>>> {
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let Some(metadata) = catalog.get(b"Metadata") else {
            return Ok(None);
        };
        let in_overlay = match metadata {
            Object::Reference(id) => self.changes().contains_key(id),
            _ => true,
        };
        let Some(Object::Stream(stream)) = self.resolve(Some(metadata))? else {
            return Ok(None);
        };
        // A stream added to the overlay holds clear bytes until a save; a
        // base stream goes through the base's decryption and filters.
        if in_overlay && stream.dict().get(b"Filter").is_none() {
            return Ok(Some(stream.data().to_vec()));
        }
        match self.base().decode_stream(&stream) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(_) => Ok(Some(stream.data().to_vec())),
        }
    }
}
