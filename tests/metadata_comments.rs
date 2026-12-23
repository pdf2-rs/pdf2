//! XMP comments are markup-free: properties inside them are not live metadata.

use pdf2::{Document, MutableDocument};

#[test]
fn commented_xmp_properties_and_attributes_are_ignored() {
    let packet = br#"<x:xmpmeta>
 <!-- <rdf:Description dc:title="Old" pdf:Producer="Old Producer"/> -->
 <rdf:Description pdf:Producer="Live Producer">
  <!-- <dc:title>Commented</dc:title> -->
  <dc:title>Live</dc:title>
  <xmp:ModifyDate>2026-12-16</xmp:ModifyDate>
 </rdf:Description>
</x:xmpmeta>"#;
    let base = Document::open(include_bytes!("fixtures/text.pdf")).expect("open text.pdf");
    let mut edit = MutableDocument::new(base);
    edit.set_metadata(packet).expect("seed packet");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let fields = reopened
        .metadata_fields()
        .expect("read metadata")
        .expect("packet present");
    assert_eq!(fields.title.as_deref(), Some("Live"));
    assert_eq!(fields.producer.as_deref(), Some("Live Producer"));
    assert_eq!(fields.modification_date.as_deref(), Some("2026-12-16"));
}
