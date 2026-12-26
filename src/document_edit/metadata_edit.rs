//! Structured XMP metadata writes through the incremental overlay.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::metadata::{self, MetadataExtras, MetadataFields};
use crate::metadata_preserve;
use crate::object::Object;
use alloc::vec::Vec;

impl MutableDocument {
    /// Write the structured XMP metadata fields (§14.3.2).
    ///
    /// Writes the present fields (`None` omits a property; an empty `Some("")`
    /// is refused), escapes XML special characters and replaces the catalog
    /// `/Metadata` stream. PDF/A identification and unmodelled properties in
    /// the current packet are carried over. Unknown elements, attributes,
    /// namespaces and namespace declarations retain their original bytes and
    /// ordering; replacement modeled properties use the canonical representation.
    ///
    /// Preservation requires valid UTF-8 and usable source spans, refuses DTDs,
    /// and applies the 1 MiB input, 128-depth, 16,384-element, 256-attribute /
    /// element, 32,768-node, 65,536-total-attribute and 4 MiB decoded-tree
    /// bounds. Legacy lexical and namespace leniency is intentional: acceptance
    /// here does not claim strict XML conformance, which is available separately
    /// through [`crate::xmp_xml::parse`]. Modeled names are recognized by their
    /// conventional qualified names as direct children or attributes of
    /// `rdf:Description`; this is not schema validation and does not reinterpret
    /// extension types. Unsupported edits are refused before the overlay changes.
    /// Use [`MutableDocument::set_metadata`] to replace a raw packet wholesale.
    pub fn set_metadata_fields(&mut self, fields: &MetadataFields) -> Result<()> {
        let extras = match self.current_metadata_packet()? {
            Some(packet) => metadata::parse_extras(&packet)?,
            None => MetadataExtras::default(),
        };
        self.set_metadata_with_extras(fields, &extras)
    }

    /// Write the structured XMP fields together with `dc:subject` keywords
    /// and `dc:language` (§14.3.2), replacing the catalog `/Metadata` stream.
    ///
    /// Like [`set_metadata_fields`](Self::set_metadata_fields), and writes
    /// `extras.keywords` as an `rdf:Bag` and `extras.language` as a
    /// single-entry `dc:language` bag; empty keywords are refused. PDF/A
    /// identification and unmodelled properties are preserved as above.
    pub fn set_metadata_with_extras(
        &mut self,
        fields: &MetadataFields,
        extras: &MetadataExtras,
    ) -> Result<()> {
        let existing = self.current_metadata_packet()?;
        let packet = match existing.as_deref() {
            Some(packet) => metadata_preserve::render(fields, extras, packet)?,
            None => metadata::render(fields, extras, None, None)?,
        };
        self.set_metadata(&packet)
    }

    /// Replace only the `dc:subject` keywords and `dc:language` entries while
    /// keeping the document's other modeled XMP fields and PDF/A identity.
    pub fn set_metadata_extras(&mut self, extras: &MetadataExtras) -> Result<()> {
        let fields = match self.current_metadata_packet()? {
            Some(packet) => metadata::parse(&packet)?,
            None => MetadataFields::default(),
        };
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
