//! Optional content configuration usage application read/write tests
//! (§8.11.4.3, Tables 100 and 101).

use pdf2::{Document, Error, MutableDocument, Object, ObjectId, OptionalContentUsageApplication};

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

fn with_as(entry: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (Existing) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /Name (NotAGroup) >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> /Configs [8 0 R 9 0 R] >>".into(),
        format!("<< /Name (Light) /BaseState /ON /ON [4 0 R] /Creator (Test) {entry} >>"),
        "<< /Name (Dark) /BaseState /OFF /OFF [5 0 R] >>".into(),
        "42".into(),
    ])
}

fn fixture() -> Vec<u8> {
    with_as("")
}

#[test]
fn usage_applications_round_trip_preserves_keys_and_configs() {
    let before = Document::open(&fixture()[..]).expect("opens");
    let before_content = before.optional_content().expect("content");
    assert!(
        before
            .optional_content_usage_applications("Light")
            .expect("reads")
            .is_empty()
    );
    let id4 = ObjectId::new(4, 0);
    let id5 = ObjectId::new(5, 0);
    let apps = vec![
        OptionalContentUsageApplication {
            event: "Print".into(),
            categories: vec!["Printer".into(), "Printer".into()],
            groups: vec![id4, id5],
        },
        OptionalContentUsageApplication {
            event: "View".into(),
            categories: vec!["Viewer".into()],
            groups: vec![],
        },
        OptionalContentUsageApplication {
            event: "Export".into(),
            categories: vec![],
            groups: vec![id5],
        },
    ];
    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    edit.set_optional_content_usage_applications("Light", Some(&apps))
        .expect("writes applications");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_usage_applications("Light")
            .expect("reads applications"),
        apps
    );
    assert!(
        doc.optional_content_usage_applications("Dark")
            .expect("other config")
            .is_empty()
    );
    let configs = doc.optional_content_configurations().expect("configs");
    assert_eq!(configs.len(), 2);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].on, vec![id4]);
    assert_eq!(configs[1].name, "Dark");
    assert_eq!(configs[1].off, vec![id5]);
    assert_eq!(doc.optional_content().expect("content"), before_content);
    let Object::Dictionary(config) = doc.get_object(ObjectId::new(8, 0)).expect("object") else {
        panic!("config is a dictionary");
    };
    assert!(config.get(b"Creator").is_some(), "unknown fields preserved");
    let Object::Dictionary(dark) = doc.get_object(ObjectId::new(9, 0)).expect("object") else {
        panic!("config is a dictionary");
    };
    assert!(dark.get(b"AS").is_none(), "other config unchanged");

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    clear
        .set_optional_content_usage_applications("Light", None)
        .expect("clears applications");
    let cleared = clear.save_incremental().expect("saves");
    let doc = Document::open(&cleared[..]).expect("reopens");
    assert!(
        doc.optional_content_usage_applications("Light")
            .expect("reads")
            .is_empty()
    );
    let Object::Dictionary(config) = doc.get_object(ObjectId::new(8, 0)).expect("object") else {
        panic!("config is a dictionary");
    };
    assert!(config.get(b"AS").is_none(), "/AS removed");
    assert!(config.get(b"Creator").is_some(), "other keys preserved");
    assert_eq!(
        doc.optional_content_configurations()
            .expect("configs")
            .len(),
        2
    );
}

#[test]
fn usage_application_reads_indirect_entries() {
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (Existing) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /Name (NotAGroup) >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> /Configs [8 0 R 9 0 R] >>".into(),
        "<< /Name (Light) /BaseState /ON /ON [4 0 R] /Creator (Test) /AS [10 0 R] >>".into(),
        "<< /Name (Dark) /BaseState /OFF /OFF [5 0 R] >>".into(),
        "<< /Event /Print /Category [/Printer] /OCGs [4 0 R 5 0 R] >>".into(),
    ];
    let pdf = build_pdf(&objects);
    let doc = Document::open(&pdf[..]).expect("opens");
    let apps = doc
        .optional_content_usage_applications("Light")
        .expect("reads");
    assert_eq!(
        apps,
        vec![OptionalContentUsageApplication {
            event: "Print".into(),
            categories: vec!["Printer".into()],
            groups: vec![ObjectId::new(4, 0), ObjectId::new(5, 0)],
        }]
    );
}

#[test]
fn malformed_usage_applications_are_refused() {
    let cases = [
        ("/AS << /Event /Print >>", "non-array /AS"),
        ("/AS [/Print]", "non-dictionary entry"),
        ("/AS [<< /Category [/A] >>]", "missing /Event"),
        ("/AS [<< /Event (Print) >>]", "non-name /Event"),
        (
            "/AS [<< /Event /Print /Category /A >>]",
            "non-array /Category",
        ),
        (
            "/AS [<< /Event /Print /Category [(A)] >>]",
            "non-name /Category entry",
        ),
        ("/AS [<< /Event /Print /OCGs 4 0 R >>]", "non-array /OCGs"),
        (
            "/AS [<< /Event /Print /OCGs [4] >>]",
            "direct /OCGs entry is not a reference",
        ),
        (
            "/AS [<< /Event /Print /OCGs [10 0 R] >>]",
            "reference to a non-dictionary",
        ),
    ];
    for (entry, label) in cases {
        let doc = Document::open(&with_as(entry)[..]).expect("opens");
        let err = doc
            .optional_content_usage_applications("Light")
            .expect_err(label);
        assert!(matches!(err, Error::Malformed { .. }), "{label}: {err:?}");
    }
}

#[test]
fn missing_configuration_is_a_form_error() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    let err = doc
        .optional_content_usage_applications("Nope")
        .expect_err("missing config");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    let err = edit
        .set_optional_content_usage_applications("Nope", Some(&[]))
        .expect_err("missing config");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let err = edit
        .set_optional_content_usage_applications("Nope", None)
        .expect_err("missing config");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let no_properties = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]);
    let doc = Document::open(&no_properties[..]).expect("opens");
    let err = doc
        .optional_content_usage_applications("Light")
        .expect_err("no properties");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
}

#[test]
fn usage_application_caps_are_enforced() {
    let long_name = "A".repeat(4097);
    let doc =
        Document::open(&with_as(&format!("/AS [<< /Event /{long_name} >>]"))[..]).expect("opens");
    let err = doc
        .optional_content_usage_applications("Light")
        .expect_err("long event name");
    assert!(matches!(err, Error::TooMany { .. }), "{err:?}");

    let mut entries = String::from("/AS [");
    for _ in 0..4097 {
        entries.push_str("<< /Event /Print >> ");
    }
    entries.push(']');
    let doc = Document::open(&with_as(&entries)[..]).expect("opens");
    let err = doc
        .optional_content_usage_applications("Light")
        .expect_err("too many entries");
    assert!(matches!(err, Error::TooMany { .. }), "{err:?}");

    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    let long_event = vec![OptionalContentUsageApplication {
        event: "E".repeat(4097),
        categories: vec![],
        groups: vec![],
    }];
    let err = edit
        .set_optional_content_usage_applications("Light", Some(&long_event))
        .expect_err("long event name on write");
    assert!(matches!(err, Error::TooMany { .. }), "{err:?}");
    let long_category = vec![OptionalContentUsageApplication {
        event: "Print".into(),
        categories: vec!["C".repeat(4097)],
        groups: vec![],
    }];
    let err = edit
        .set_optional_content_usage_applications("Light", Some(&long_category))
        .expect_err("long category on write");
    assert!(matches!(err, Error::TooMany { .. }), "{err:?}");
    let undeclared = vec![OptionalContentUsageApplication {
        event: "Print".into(),
        categories: vec![],
        groups: vec![ObjectId::new(6, 0)],
    }];
    let err = edit
        .set_optional_content_usage_applications("Light", Some(&undeclared))
        .expect_err("undeclared group");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let empty_event = vec![OptionalContentUsageApplication {
        event: String::new(),
        categories: vec![],
        groups: vec![],
    }];
    let err = edit
        .set_optional_content_usage_applications("Light", Some(&empty_event))
        .expect_err("empty event");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let massive = vec![OptionalContentUsageApplication {
        event: "Print".into(),
        categories: vec!["Printer".into(); 4097],
        groups: vec![],
    }];
    let err = edit
        .set_optional_content_usage_applications("Light", Some(&massive))
        .expect_err("too many categories");
    assert!(matches!(err, Error::TooMany { .. }), "{err:?}");
    let saved = edit.save_incremental().expect("saves unchanged document");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert!(
        doc.optional_content_usage_applications("Light")
            .expect("reads")
            .is_empty()
    );
}

#[test]
fn nul_in_authored_usage_names_is_refused() {
    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    let cases = [
        OptionalContentUsageApplication {
            event: "Ev\0".into(),
            categories: vec![],
            groups: vec![],
        },
        OptionalContentUsageApplication {
            event: "Print".into(),
            categories: vec!["Cat\0".into()],
            groups: vec![],
        },
    ];
    for app in cases {
        let err = edit
            .set_optional_content_usage_applications("Light", Some(&[app]))
            .expect_err("NUL name refused");
        assert!(matches!(err, Error::Malformed { .. }), "{err:?}");
    }
    assert!(edit.changes().is_empty());
}

#[test]
fn empty_event_and_category_names_are_refused_on_read() {
    for entry in [
        "/AS [<< /Event / >>]",
        "/AS [<< /Event /Print /Category [/] >>]",
    ] {
        let doc = Document::open(&with_as(entry)[..]).expect("opens");
        let err = doc
            .optional_content_usage_applications("Light")
            .expect_err("empty usage name refused");
        assert!(matches!(err, Error::Malformed { .. }), "{entry}: {err:?}");
    }
}
