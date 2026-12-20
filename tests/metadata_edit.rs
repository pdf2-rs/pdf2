use pdf2::{Document, MetadataFields, MutableDocument};

fn opened() -> Document {
    Document::open(include_bytes!("fixtures/text.pdf")).expect("open text.pdf")
}

#[test]
fn set_metadata_fields_round_trips_all_fields_and_escapes_xml() {
    let fields = MetadataFields {
        title: Some("A & B <title> \"quoted\" 'apostrophe'".into()),
        creator: Some("Ada & Grace".into()),
        description: Some("Line <1> & line >2".into()),
        producer: Some("pdf2 <test>".into()),
        creation_date: Some("2026-12-15T10:00:00Z".into()),
        modification_date: Some("2026-12-16T11:30:00+02:00".into()),
    };
    let mut edit = MutableDocument::new(opened());
    edit.set_metadata_fields(&fields).expect("write metadata");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let read = reopened
        .metadata_fields()
        .expect("read metadata")
        .expect("packet present");
    assert_eq!(read, fields);
}

#[test]
fn absent_fields_are_omitted_and_empty_fields_are_refused() {
    let fields = MetadataFields {
        title: Some("Only a title".into()),
        ..Default::default()
    };
    let mut edit = MutableDocument::new(opened());
    edit.set_metadata_fields(&fields).expect("write metadata");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let read = reopened
        .metadata_fields()
        .expect("read metadata")
        .expect("packet present");
    assert_eq!(read, fields);
    assert_eq!(read.creator, None);

    let empty = MetadataFields {
        creator: Some(String::new()),
        ..Default::default()
    };
    let error = MutableDocument::new(opened())
        .set_metadata_fields(&empty)
        .expect_err("empty field refused");
    assert!(matches!(error, pdf2::Error::Malformed { .. }), "{error:?}");
}

#[test]
fn set_metadata_fields_preserves_existing_pdf_a_identification() {
    let packet = b"<?xpacket begin=''?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/' pdfaid:part='2' pdfaid:conformance='b'><dc:title xmlns:dc='http://purl.org/dc/elements/1.1/'>Old</dc:title></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>";
    let mut edit = MutableDocument::new(opened());
    edit.set_metadata(packet).expect("seed packet");
    edit.set_metadata_fields(&MetadataFields {
        title: Some("New".into()),
        ..Default::default()
    })
    .expect("write fields");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let fields = reopened
        .metadata_fields()
        .expect("read fields")
        .expect("packet present");
    assert_eq!(fields.title.as_deref(), Some("New"));
    let raw = String::from_utf8(reopened.metadata().expect("raw").expect("packet")).expect("utf8");
    assert!(raw.contains("<pdfaid:part>2</pdfaid:part>"), "{raw}");
    assert!(
        raw.contains("<pdfaid:conformance>b</pdfaid:conformance>"),
        "{raw}"
    );
}

#[test]
fn an_oversized_field_is_refused_at_the_reader_limit() {
    let fields = MetadataFields {
        title: Some("x".repeat(4097)),
        ..Default::default()
    };
    let error = MutableDocument::new(opened())
        .set_metadata_fields(&fields)
        .expect_err("oversized field refused");
    assert!(
        matches!(
            error,
            pdf2::Error::TooMany {
                what: "an XMP metadata field",
                ..
            }
        ),
        "{error:?}"
    );
}
