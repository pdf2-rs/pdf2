//! Optional content configuration `/Creator` read/write tests
//! (§8.11.4.3, Table 100).

use pdf2::{Document, Error, MutableDocument, Object, ObjectId};

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn with_default(entry: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        format!("<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON {entry} >> /Configs [7 0 R 8 0 R] >>"),
        "<< /Name (Light) /BaseState /ON /ON [4 0 R] /Creator (LightApp) >>".into(),
        "<< /Name (Dark) /BaseState /OFF /OFF [5 0 R] >>".into(),
    ])
}

fn fixture() -> Vec<u8> {
    with_default("/Creator (DefaultApp)")
}

#[test]
fn creators_read_from_default_and_named_configurations() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    assert_eq!(
        doc.optional_content_default_creator().expect("default"),
        Some("DefaultApp".into())
    );
    assert_eq!(
        doc.optional_content_configuration_creator("Light")
            .expect("named"),
        Some("LightApp".into())
    );
    assert_eq!(
        doc.optional_content_configuration_creator("Dark")
            .expect("named without creator"),
        None
    );
}

#[test]
fn creator_set_and_clear_round_trips_preserving_entries() {
    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    edit.set_optional_content_configuration_creator("Light", Some("Edited"))
        .expect("sets named creator");
    edit.set_optional_content_configuration_creator("Dark", Some("DarkApp"))
        .expect("sets second named creator");
    edit.set_optional_content_default_creator(Some("EditedDefault"))
        .expect("sets default creator");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_configuration_creator("Light")
            .expect("named"),
        Some("Edited".into())
    );
    assert_eq!(
        doc.optional_content_configuration_creator("Dark")
            .expect("named"),
        Some("DarkApp".into())
    );
    assert_eq!(
        doc.optional_content_default_creator().expect("default"),
        Some("EditedDefault".into())
    );
    let configs = doc.optional_content_configurations().expect("configs");
    assert_eq!(configs.len(), 2);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].on, vec![ObjectId::new(4, 0)]);
    assert_eq!(configs[1].name, "Dark");
    assert_eq!(configs[1].off, vec![ObjectId::new(5, 0)]);

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    clear
        .set_optional_content_configuration_creator("Light", None)
        .expect("clears named creator");
    clear
        .set_optional_content_default_creator(None)
        .expect("clears default creator");
    let saved = clear.save_incremental().expect("saves clear");
    let doc = Document::open(&saved[..]).expect("reopens clear");
    assert_eq!(
        doc.optional_content_configuration_creator("Light")
            .expect("named"),
        None
    );
    assert_eq!(
        doc.optional_content_configuration_creator("Dark")
            .expect("other named"),
        Some("DarkApp".into())
    );
    assert_eq!(
        doc.optional_content_default_creator().expect("default"),
        None
    );
    let Object::Dictionary(properties) = doc.get_object(ObjectId::new(6, 0)).expect("object")
    else {
        panic!("properties is a dictionary");
    };
    let Some(Object::Dictionary(default)) = properties.get(b"D") else {
        panic!("default config is a dictionary");
    };
    assert!(default.get(b"BaseState").is_some(), "other /D keys kept");
    assert_eq!(
        doc.optional_content_configurations()
            .expect("configs")
            .len(),
        2
    );
}

#[test]
fn default_creator_creation_and_null_values() {
    let no_default = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /Configs [7 0 R] >>".into(),
        "<< /Name (Light) /BaseState /ON /Creator (LightApp) >>".into(),
    ]);
    let doc = Document::open(&no_default[..]).expect("opens");
    assert_eq!(
        doc.optional_content_default_creator().expect("absent"),
        None
    );
    let mut edit = MutableDocument::new(Document::open(&no_default[..]).expect("opens"));
    edit.set_optional_content_default_creator(Some("Created"))
        .expect("creates default creator");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_default_creator().expect("default"),
        Some("Created".into())
    );
    assert_eq!(
        doc.optional_content_configuration_creator("Light")
            .expect("named"),
        Some("LightApp".into())
    );

    let null_creator = with_default("/Creator null");
    let doc = Document::open(&null_creator[..]).expect("opens");
    assert_eq!(doc.optional_content_default_creator().expect("null"), None);
}

#[test]
fn malformed_and_oversized_creators_are_refused() {
    for entry in ["/Creator 42", "/Creator /Name", "/Creator (Bad\\nApp)"] {
        let doc = Document::open(&with_default(entry)[..]).expect("opens");
        let err = doc
            .optional_content_default_creator()
            .expect_err("malformed creator");
        assert!(matches!(err, Error::Malformed { .. }), "{entry}: {err:?}");
    }
    let long = format!("/Creator ({})", "x".repeat(4097));
    let doc = Document::open(&with_default(&long)[..]).expect("opens");
    let err = doc
        .optional_content_default_creator()
        .expect_err("long creator");
    assert!(matches!(err, Error::TooMany { .. }), "{err:?}");

    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    let long_creator = "x".repeat(4097);
    for creator in [long_creator.as_str(), "A\tB", "A\0B"] {
        let err = edit
            .set_optional_content_configuration_creator("Light", Some(creator))
            .expect_err("invalid named creator");
        assert!(
            matches!(err, Error::TooMany { .. } | Error::Malformed { .. }),
            "{creator:?}: {err:?}"
        );
        let err = edit
            .set_optional_content_default_creator(Some(creator))
            .expect_err("invalid default creator");
        assert!(
            matches!(err, Error::TooMany { .. } | Error::Malformed { .. }),
            "{creator:?}: {err:?}"
        );
    }
    let err = edit
        .set_optional_content_configuration_creator("", Some("App"))
        .expect_err("empty config name");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let err = edit
        .set_optional_content_configuration_creator("Missing", Some("App"))
        .expect_err("unknown config name");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let err = edit
        .set_optional_content_configuration_creator("Missing", None)
        .expect_err("unknown config clear");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let saved = edit.save_incremental().expect("saves unchanged");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_configuration_creator("Light")
            .expect("named"),
        Some("LightApp".into())
    );
    assert_eq!(
        doc.optional_content_default_creator().expect("default"),
        Some("DefaultApp".into())
    );

    let no_properties = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]);
    let doc = Document::open(&no_properties[..]).expect("opens");
    assert_eq!(doc.optional_content_default_creator().expect("none"), None);
    let err = doc
        .optional_content_configuration_creator("Light")
        .expect_err("no properties");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let mut edit = MutableDocument::new(Document::open(&no_properties[..]).expect("opens"));
    let err = edit
        .set_optional_content_default_creator(Some("App"))
        .expect_err("no properties write");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
}
