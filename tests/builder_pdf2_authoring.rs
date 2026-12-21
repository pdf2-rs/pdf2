//! New-document authoring through `DocumentBuilder`: embedded and associated
//! files, page measurements/geospatial/piece info, requirements and catalog
//! language, marked flag and open action.

use pdf2::{
    CoordinateSystem, Dictionary, Document, DocumentBuilder, DocumentRequirement, Error,
    Geospatial, LinkAction, Measurement, Object, PdfDate, Rect, Stream,
};

fn builder_with_two_pages() -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 100.0), Vec::new());
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), Vec::new());
    builder
}

#[test]
fn attachments_and_page_associations_round_trip_and_refuse_bad_names() {
    let mut builder = builder_with_two_pages();
    builder
        .attach_file("notes.txt", b"hello", Some("A note"))
        .expect("attach a");
    builder
        .attach_file_with_relationship("data.csv", b"1,2", None, Some("Data"))
        .expect("attach b");
    builder
        .attach_file_to_page(
            1,
            "page.bin",
            b"page data",
            Some("Page file"),
            Some("Source"),
        )
        .expect("attach page");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let files = reopened.embedded_files().expect("embedded");
    assert_eq!(files.len(), 3);
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["data.csv", "notes.txt", "page.bin"]);
    let note = files.iter().find(|f| f.name == "notes.txt").expect("note");
    assert_eq!(note.description.as_deref(), Some("A note"));
    assert_eq!(
        reopened.embedded_file_data(note).expect("note data"),
        b"hello"
    );
    let associated = reopened.associated_files().expect("associated");
    assert_eq!(associated.len(), 1);
    assert_eq!(associated[0].0, Some(1));
    assert_eq!(associated[0].1.filename.as_deref(), Some("page.bin"));
    assert_eq!(associated[0].1.description.as_deref(), Some("Page file"));
    assert_eq!(associated[0].1.relationship.as_deref(), Some("Source"));
    assert_eq!(
        reopened
            .associated_file_data(&associated[0].1)
            .expect("page data"),
        b"page data"
    );

    let before = builder.save().expect("save before refusals");
    for (result, what) in [
        (builder.attach_file("", b"x", None), "empty name"),
        (builder.attach_file("a/b", b"x", None), "path name"),
        (
            builder.attach_file("notes.txt", b"x", None),
            "duplicate name",
        ),
        (
            builder.attach_file_with_relationship("rel.bin", b"x", None, Some("")),
            "empty relationship",
        ),
        (
            builder.attach_file_to_page(5, "far.bin", b"x", None, None),
            "out-of-range page",
        ),
        (
            builder.attach_file_to_page(1, "page.bin", b"x", None, None),
            "duplicate page association",
        ),
    ] {
        assert!(result.is_err(), "{what} should be refused");
    }
    assert_eq!(builder.save().expect("save after refusals"), before);
}

#[test]
fn measurements_geospatial_and_piece_info_round_trip_and_clear() {
    let mut builder = builder_with_two_pages();
    let measurement = Measurement {
        subtype: "RL".to_owned(),
        scale_ratio: Some("1 in = 1 ft".to_owned()),
    };
    builder
        .set_page_measurement(0, Some(&measurement))
        .expect("measurement");
    let geospatial = Geospatial {
        bounds: vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0],
        gcs: CoordinateSystem {
            kind: Some("GEOGCS".to_owned()),
            epsg: Some(4326),
            wkt: Some("WGS 84".to_owned()),
        },
        dcs: Some(CoordinateSystem {
            kind: Some("PROJCS".to_owned()),
            epsg: None,
            wkt: Some("Display".to_owned()),
        }),
        pdu: vec!["M".to_owned(), "KM".to_owned()],
        gpts: vec![10.0, 20.0, 30.0, 40.0],
        lpts: vec![0.0, 0.0, 1.0, 1.0],
        pcsm: Some(vec![
            1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
        ]),
    };
    builder
        .set_page_geospatial(1, Some(&geospatial))
        .expect("geospatial");
    let date = PdfDate::parse("D:20261221120000Z").expect("date");
    let mut private = Dictionary::new();
    private.insert("X", Object::Integer(1));
    builder
        .set_page_piece(0, "MyApp", Some(&date), Some(Object::Dictionary(private)))
        .expect("piece dict");
    builder
        .set_page_piece(
            1,
            "StreamApp",
            None,
            Some(Object::Stream(Stream::new(
                Dictionary::new(),
                b"private".to_vec(),
            ))),
        )
        .expect("piece stream");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.measurements(0).expect("measurements")[0],
        measurement
    );
    assert_eq!(
        reopened.geospatial(1).expect("geospatial"),
        Some(geospatial.clone())
    );
    let pieces = reopened.page_piece_info(0).expect("pieces");
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].application, "MyApp");
    assert_eq!(
        pieces[0]
            .last_modified
            .as_ref()
            .map(PdfDate::format)
            .as_deref(),
        Some("D:20261221120000Z")
    );
    assert_eq!(pieces[0].private_type.as_deref(), Some("dictionary"));
    let stream_pieces = reopened.page_piece_info(1).expect("stream pieces");
    assert_eq!(stream_pieces[0].private_type.as_deref(), Some("stream"));

    let empty_measure = Measurement {
        subtype: String::new(),
        scale_ratio: None,
    };
    let before = builder.save().expect("save before refusals");
    assert!(
        builder
            .set_page_measurement(0, Some(&empty_measure))
            .is_err()
    );
    assert!(builder.set_page_measurement(2, Some(&measurement)).is_err());
    let bad_geo = Geospatial {
        pcsm: Some(vec![1.0; 11]),
        ..geospatial
    };
    assert!(builder.set_page_geospatial(1, Some(&bad_geo)).is_err());
    assert!(builder.set_page_piece(0, "", None, None).is_err());
    assert!(builder.set_page_piece(5, "App", None, None).is_err());
    assert_eq!(builder.save().expect("save after refusals"), before);

    builder
        .set_page_measurement(0, None)
        .expect("clear measure");
    builder.set_page_geospatial(1, None).expect("clear geo");
    builder.clear_page_piece(0, "MyApp").expect("clear piece");
    builder.clear_page_piece_info(1).expect("clear piece info");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert!(reopened.measurements(0).expect("measurements").is_empty());
    assert_eq!(reopened.geospatial(1).expect("geospatial"), None);
    assert!(reopened.page_piece_info(0).expect("pieces").is_empty());
    assert!(reopened.page_piece_info(1).expect("pieces").is_empty());
}

#[test]
fn requirements_round_trip_replace_clear_and_refuse_invalid_entries() {
    let mut builder = builder_with_two_pages();
    let requirements = vec![
        DocumentRequirement {
            requirement_type: Some("Requirement".to_owned()),
            subtype: "PDFA".to_owned(),
            version: Some("1".to_owned()),
            info: Some("Archive".to_owned()),
        },
        DocumentRequirement {
            requirement_type: None,
            subtype: "Other".to_owned(),
            version: None,
            info: None,
        },
    ];
    builder.set_requirements(&requirements).expect("set reqs");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(reopened.requirements().expect("requirements"), requirements);

    let before = builder.save().expect("save before refusal");
    let empty_text = DocumentRequirement {
        requirement_type: None,
        subtype: String::new(),
        version: None,
        info: None,
    };
    assert!(builder.set_requirements(&[empty_text]).is_err());
    assert!(builder.set_requirements(&requirements).is_ok());
    assert_eq!(builder.save().expect("save after refusal"), before);

    builder.set_requirements(&[]).expect("empty slice clears");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert!(reopened.requirements().expect("requirements").is_empty());
    assert!(
        !reopened
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"Requirements")
    );
}

#[test]
fn catalog_language_marked_and_open_action_round_trip_and_clear() {
    let mut builder = builder_with_two_pages();
    builder
        .set_document_language(Some("de-DE"))
        .expect("language");
    builder.set_marked(true).expect("marked");
    builder.set_open_action_page(1).expect("open action page");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.document_language().expect("lang"),
        Some("de-DE".to_owned())
    );
    assert!(reopened.is_tagged().expect("tagged"));
    let action = reopened.open_action().expect("open action");
    assert!(matches!(
        action,
        Some(LinkAction::GoTo(destination)) if destination.page == Some(1)
    ));

    let before = builder.save().expect("save before refusals");
    assert!(builder.set_open_action_page(5).is_err());
    assert_eq!(builder.save().expect("save after refusal"), before);

    builder
        .set_open_action_uri("https://example.org/")
        .expect("uri");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let action = reopened.open_action().expect("open action");
    assert!(matches!(
        action,
        Some(LinkAction::Uri(uri)) if uri == "https://example.org/"
    ));

    builder.set_document_language(None).expect("clear lang");
    builder.set_marked(false).expect("clear marked");
    builder.clear_open_action().expect("clear open action");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(reopened.document_language().expect("lang"), None);
    assert!(!reopened.is_tagged().expect("tagged"));
    assert_eq!(reopened.open_action().expect("open action"), None);
    assert!(
        !reopened
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"MarkInfo")
    );
    assert!(
        !reopened
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"OpenAction")
    );
}

#[test]
fn encrypted_builder_keeps_attachments_and_pdf2_metadata_readable() {
    let mut builder = builder_with_two_pages();
    builder
        .attach_file("secret.bin", b"secret bytes", Some("Secret"))
        .expect("attach");
    builder
        .set_requirements(&[DocumentRequirement {
            requirement_type: None,
            subtype: "PDFA".to_owned(),
            version: Some("2".to_owned()),
            info: None,
        }])
        .expect("requirements");
    builder
        .set_document_language(Some("fr-FR"))
        .expect("language");
    builder.encrypt(b"user", b"owner", -4);
    let bytes = builder.save().expect("save encrypted");
    assert!(!String::from_utf8_lossy(&bytes).contains("secret bytes"));
    let reopened = Document::open_with_password(bytes, b"user").expect("reopen encrypted");
    let files = reopened.embedded_files().expect("files");
    assert_eq!(files[0].name, "secret.bin");
    assert_eq!(
        reopened.embedded_file_data(&files[0]).expect("data"),
        b"secret bytes"
    );
    assert_eq!(reopened.requirements().expect("reqs")[0].subtype, "PDFA");
    assert_eq!(
        reopened.document_language().expect("lang"),
        Some("fr-FR".to_owned())
    );
}

#[test]
fn invalid_attachment_names_return_errors_not_partial_documents() {
    let mut builder = builder_with_two_pages();
    assert!(matches!(
        builder.attach_file("..", b"x", None),
        Err(Error::Malformed { .. })
    ));
    let files = Document::open(builder.save().expect("save"))
        .expect("reopen")
        .embedded_files()
        .expect("files");
    assert!(files.is_empty());
}
