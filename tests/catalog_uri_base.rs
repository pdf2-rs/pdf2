use pdf2::{Document, Error, MutableDocument, Object};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn document(objects: &[&str]) -> Document {
    let bodies: Vec<String> = objects.iter().map(|body| (*body).to_owned()).collect();
    Document::open(pdf(&bodies)).expect("opens")
}

fn catalog_with(entry: &str) -> Document {
    document(&[
        &format!("<< /Type /Catalog /Pages 2 0 R {entry} >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ])
}

#[test]
fn absent_or_null_uri_dictionary_or_base_reads_none() {
    for entry in [
        "",
        "/URI null",
        "/URI << /Keep 1 >>",
        "/URI << /Base null >>",
    ] {
        let document = catalog_with(entry);
        assert_eq!(
            document.document_base_uri().expect("base"),
            None,
            "entry={entry}"
        );
    }
    let document = document(&[
        "<< /Type /Catalog /Pages 2 0 R /URI 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "null",
    ]);
    assert_eq!(document.document_base_uri().expect("base"), None);
}

#[test]
fn base_uri_reads_direct_and_indirect_strings() {
    let direct = catalog_with("/URI << /Base (https://example.org/docs/) >>");
    assert_eq!(
        direct.document_base_uri().expect("base").as_deref(),
        Some("https://example.org/docs/")
    );
    let indirect = document(&[
        "<< /Type /Catalog /Pages 2 0 R /URI 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Base 4 0 R /Keep (x) >>",
        "(https://example.org/indirect/)",
    ]);
    assert_eq!(
        indirect.document_base_uri().expect("base").as_deref(),
        Some("https://example.org/indirect/")
    );
    let hex = catalog_with("/URI << /Base <68747470733A2F2F6578616D706C652E636F6D2F> >>");
    assert_eq!(
        hex.document_base_uri().expect("base").as_deref(),
        Some("https://example.com/")
    );
}

#[test]
fn set_base_uri_round_trips_preserving_other_entries() {
    let base =
        catalog_with("/Lang (en-US) /URI << /Base (https://old.example/) /Keep (keep-me) >>");
    let mut edit = MutableDocument::new(base);
    edit.set_document_base_uri(Some("https://new.example/base/"))
        .expect("set");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        reopened.document_base_uri().expect("base").as_deref(),
        Some("https://new.example/base/")
    );
    assert_eq!(
        reopened.document_language().expect("lang").as_deref(),
        Some("en-US")
    );
    let catalog = reopened.catalog().expect("catalog");
    let catalog = catalog.as_dict().expect("catalog dictionary");
    assert_eq!(catalog.get(b"Type"), Some(&Object::name("Catalog")));
    let uri = catalog
        .get(b"URI")
        .and_then(Object::as_dict)
        .expect("/URI dictionary");
    assert_eq!(
        uri.get(b"Keep")
            .and_then(Object::as_string)
            .map(|text| text.text_value())
            .as_deref(),
        Some("keep-me")
    );

    let mut clear = MutableDocument::new(reopened);
    clear.clear_document_base_uri().expect("clear");
    let cleared = Document::open(clear.save_incremental().expect("save")).expect("reopens");
    assert_eq!(cleared.document_base_uri().expect("base"), None);
    assert_eq!(
        cleared.document_language().expect("lang").as_deref(),
        Some("en-US")
    );
    let catalog = cleared.catalog().expect("catalog");
    let uri = catalog
        .as_dict()
        .and_then(|dict| dict.get(b"URI"))
        .and_then(Object::as_dict)
        .expect("/URI dictionary preserved");
    assert!(uri.get(b"Base").is_none());
    assert_eq!(
        uri.get(b"Keep")
            .and_then(Object::as_string)
            .map(|text| text.text_value())
            .as_deref(),
        Some("keep-me")
    );
}

#[test]
fn set_creates_uri_dictionary_and_clear_drops_it_when_empty() {
    let base = catalog_with("/Lang (fr)");
    let mut edit = MutableDocument::new(base);
    edit.set_document_base_uri(Some("https://example.org/"))
        .expect("set");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        reopened.document_base_uri().expect("base").as_deref(),
        Some("https://example.org/")
    );
    let mut clear = MutableDocument::new(reopened);
    clear.set_document_base_uri(None).expect("clear");
    let cleared = Document::open(clear.save_incremental().expect("save")).expect("reopens");
    assert_eq!(cleared.document_base_uri().expect("base"), None);
    assert_eq!(
        cleared.document_language().expect("lang").as_deref(),
        Some("fr")
    );
    let catalog = cleared.catalog().expect("catalog");
    assert!(
        catalog
            .as_dict()
            .expect("catalog dictionary")
            .get(b"URI")
            .is_none()
    );

    let mut absent = MutableDocument::new(catalog_with(""));
    absent.clear_document_base_uri().expect("clear absent");
    assert!(absent.changes().is_empty());
}

#[test]
fn malformed_uri_and_base_types_are_refused() {
    for entry in [
        "/URI 7",
        "/URI /Name",
        "/URI (not a dictionary)",
        "/URI [<< /Base (https://example.org/) >>]",
    ] {
        let document = catalog_with(entry);
        assert!(
            matches!(document.document_base_uri(), Err(Error::Malformed { .. })),
            "entry={entry}"
        );
    }
    let indirect = document(&[
        "<< /Type /Catalog /Pages 2 0 R /URI 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "42",
    ]);
    assert!(matches!(
        indirect.document_base_uri(),
        Err(Error::Malformed { .. })
    ));
    for base in [
        "/Base /Name",
        "/Base 7",
        "/Base [ (https://example.org/) ]",
        "/Base << /X 1 >>",
    ] {
        let document = catalog_with(&format!("/URI << {base} >>"));
        assert!(
            matches!(document.document_base_uri(), Err(Error::Malformed { .. })),
            "base={base}"
        );
    }
}

#[test]
fn invalid_and_overlong_base_uris_are_refused() {
    let overlong = "x".repeat(4097);
    let document = catalog_with(&format!("/URI << /Base ({overlong}) >>"));
    assert!(matches!(
        document.document_base_uri(),
        Err(Error::TooMany {
            what: "a catalog string",
            limit: 4096
        })
    ));
    for base in [
        "(https://example.org/caf\\351)",
        "<FEFF0068007400740070003A002F002F0078002F>",
        "<68747470733A2F2F6578616D706C652E6F72672F0A>",
    ] {
        let document = catalog_with(&format!("/URI << /Base {base} >>"));
        assert!(
            matches!(document.document_base_uri(), Err(Error::Malformed { .. })),
            "base={base}"
        );
    }
    let empty = catalog_with("/URI << /Base () >>");
    assert!(matches!(
        empty.document_base_uri(),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn setter_refuses_invalid_values_and_non_dictionary_uri_atomically() {
    let mut edit = MutableDocument::new(catalog_with(
        "/URI << /Base (https://old.example/) /Keep (keep-me) >>",
    ));
    let before = edit.save_incremental().expect("save");
    let overlong = "x".repeat(4097);
    assert!(matches!(
        edit.set_document_base_uri(Some(&overlong)),
        Err(Error::TooMany {
            what: "a catalog string",
            limit: 4096
        })
    ));
    for value in [
        "",
        "https://example.org/caf\u{e9}",
        "https://example.org/\n",
    ] {
        assert!(
            matches!(
                edit.set_document_base_uri(Some(value)),
                Err(Error::Malformed { .. })
            ),
            "value={value:?}"
        );
    }
    assert!(edit.changes().is_empty());
    assert_eq!(edit.save_incremental().expect("save"), before);

    let mut malformed = MutableDocument::new(catalog_with("/URI 7"));
    assert!(matches!(
        malformed.set_document_base_uri(Some("https://example.org/")),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        malformed.set_document_base_uri(None),
        Err(Error::Malformed { .. })
    ));
    assert!(malformed.changes().is_empty());
}
