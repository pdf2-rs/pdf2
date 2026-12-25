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

#[test]
fn structured_edit_preserves_custom_namespace_properties_byte_for_byte() {
    let packet = br#"<?xpacket begin=''?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/' xmlns:xmp='http://ns.adobe.com/xap/1.0/' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/' xmlns:ex='urn:example:extension' ex:owner='A &amp; B'><dc:title>Old title</dc:title><dc:creator>Old author</dc:creator><pdf:Producer>Old producer</pdf:Producer><xmp:CreateDate>2020-01-01T00:00:00Z</xmp:CreateDate><xmp:ModifyDate>2020-01-02T00:00:00Z</xmp:ModifyDate><pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance><ex:Details ex:mode='raw &amp; stable'><ex:Nested ex:flag='yes'>Custom &amp; nested</ex:Nested></ex:Details><ex:After>last</ex:After></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"#;
    let custom = "<ex:Details ex:mode='raw &amp; stable'><ex:Nested ex:flag='yes'>Custom &amp; nested</ex:Nested></ex:Details><ex:After>last</ex:After>";
    let mut seeded = MutableDocument::new(opened());
    seeded.set_metadata(packet).expect("seed packet");
    let seeded = seeded.save_incremental().expect("save seed");
    let mut edit = MutableDocument::new(Document::open(&seeded[..]).expect("reopen seed"));
    let fields = MetadataFields {
        title: Some("New title".into()),
        creator: Some("New author".into()),
        description: Some("New description".into()),
        producer: Some("New producer".into()),
        creation_date: Some("2026-12-25T01:00:00Z".into()),
        modification_date: Some("2026-12-25T02:00:00Z".into()),
    };
    edit.set_metadata_fields(&fields).expect("edit fields");
    let saved = edit.save_incremental().expect("save edit");
    let reopened = Document::open(&saved[..]).expect("reopen edit");
    assert_eq!(
        reopened.metadata_fields().expect("fields").expect("packet"),
        fields
    );
    let raw = String::from_utf8(reopened.metadata().expect("raw").expect("packet")).expect("utf8");
    assert!(raw.contains("ex:owner='A &amp; B'"), "{raw}");
    assert!(raw.contains(custom), "{raw}");
    assert!(raw.contains("xmlns:ex='urn:example:extension'"), "{raw}");
    assert!(raw.contains("<pdfaid:part>2</pdfaid:part>"), "{raw}");
    assert!(
        raw.contains("<pdfaid:conformance>b</pdfaid:conformance>"),
        "{raw}"
    );
    assert!(!raw.contains("Old title"), "{raw}");
    assert!(!raw.contains("Old author"), "{raw}");
}

#[test]
fn malformed_existing_packet_is_refused_atomically() {
    let packet = br#"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description xmlns:ex='urn:example:extension'><ex:Keep>value</rdf:Description></rdf:RDF></x:xmpmeta>"#;
    let mut seeded = MutableDocument::new(opened());
    seeded.set_metadata(packet).expect("seed malformed packet");
    let seeded = seeded.save_incremental().expect("save seed");
    let mut edit = MutableDocument::new(Document::open(&seeded[..]).expect("reopen seed"));
    let error = edit
        .set_metadata_fields(&MetadataFields {
            title: Some("Replacement".into()),
            ..Default::default()
        })
        .expect_err("malformed XML refused");
    assert!(matches!(error, pdf2::Error::Malformed { .. }), "{error:?}");
    assert!(edit.changes().is_empty(), "failed edit changed the overlay");
    let saved = edit.save_incremental().expect("save unchanged edit");
    let reopened = Document::open(&saved[..]).expect("reopen unchanged edit");
    assert_eq!(
        reopened.metadata().expect("raw").expect("packet"),
        packet,
        "failed edit dropped or replaced the original packet"
    );
}

#[test]
fn preservation_refuses_an_oversized_result_atomically() {
    let prefix = br#"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><!--"#;
    let suffix = br#"--><rdf:Description xmlns:ex='urn:example:extension'><ex:Keep>value</ex:Keep></rdf:Description></rdf:RDF></x:xmpmeta>"#;
    let mut packet = prefix.to_vec();
    packet.resize((1 << 20) - 128 - suffix.len(), b'x');
    packet.extend_from_slice(suffix);
    let mut seeded = MutableDocument::new(opened());
    seeded.set_metadata(&packet).expect("seed bounded packet");
    let seeded = seeded.save_incremental().expect("save seed");
    let mut edit = MutableDocument::new(Document::open(&seeded[..]).expect("reopen seed"));
    let error = edit
        .set_metadata_fields(&MetadataFields {
            title: Some("Replacement".into()),
            ..Default::default()
        })
        .expect_err("oversized result refused");
    assert!(
        matches!(
            error,
            pdf2::Error::TooMany {
                what: "XMP metadata bytes",
                ..
            }
        ),
        "{error:?}"
    );
    assert!(edit.changes().is_empty(), "failed edit changed the overlay");
    let saved = edit.save_incremental().expect("save unchanged edit");
    let reopened = Document::open(&saved[..]).expect("reopen unchanged edit");
    assert_eq!(reopened.metadata().expect("raw").expect("packet"), packet);
}
