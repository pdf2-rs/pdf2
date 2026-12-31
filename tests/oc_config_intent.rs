//! Optional content configuration `/Intent` read/write tests
//! (§8.11.4.3, Table 99).

use pdf2::{
    Document, Error, MutableDocument, Object, ObjectId, OptionalContentConfigurationIntent,
};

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

fn intent(names: &[&str]) -> OptionalContentConfigurationIntent {
    OptionalContentConfigurationIntent {
        names: names.iter().map(|name| (*name).into()).collect(),
    }
}

fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /D 9 0 R /Configs 10 0 R /Keep (props) >>".into(),
        "<< /Name (Light) /BaseState /ON /ON [4 0 R] /Creator (LightApp) /Intent /Design >>".into(),
        "<< /Name (Dark) /BaseState /OFF /OFF [5 0 R] /Intent [/View /Design] >>".into(),
        "<< /BaseState /ON /Intent /All /Creator (DefaultApp) >>".into(),
        "[7 0 R 8 0 R]".into(),
    ])
}

fn with_default(entry: &str) -> Vec<u8> {
    build_pdf(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /D << /BaseState /ON {entry} >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn with_named(entry: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        format!(
            "<< /D << /BaseState /ON >> /Configs [<< /Name (Bad) /BaseState /ON {entry} >>] >>"
        ),
    ])
}

#[test]
fn intent_reads_default_and_named_configurations() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    assert_eq!(
        doc.optional_content_default_intent().expect("default"),
        intent(&["All"])
    );
    assert_eq!(
        doc.optional_content_configuration_intent("Light")
            .expect("named"),
        intent(&["Design"])
    );
    assert_eq!(
        doc.optional_content_configuration_intent("Dark")
            .expect("named array"),
        intent(&["View", "Design"])
    );

    for (entry, expected) in [
        ("", intent(&["View"])),
        ("/Intent null", intent(&["View"])),
        ("/Intent /Design", intent(&["Design"])),
        ("/Intent [/Design /All]", intent(&["Design", "All"])),
    ] {
        let doc = Document::open(&with_default(entry)[..]).expect("opens");
        assert_eq!(
            doc.optional_content_default_intent()
                .expect("reads default"),
            expected,
            "{entry}"
        );
    }

    let no_properties = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]);
    let doc = Document::open(&no_properties[..]).expect("opens");
    assert_eq!(
        doc.optional_content_default_intent().expect("absent"),
        intent(&["View"])
    );
    let err = doc
        .optional_content_configuration_intent("Light")
        .expect_err("no properties");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
}

#[test]
fn default_intent_honours_a_selected_configuration() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Name (Light) /BaseState /ON /Intent /Design >>".into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON /AS /Light /Intent /View >> /Configs [4 0 R] >>"
            .into(),
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert_eq!(
        doc.optional_content_default_intent().expect("selected"),
        intent(&["Design"])
    );
}

#[test]
fn intent_set_and_clear_round_trips_preserving_entries_and_indirect_configs() {
    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    edit.set_optional_content_configuration_intent("Light", &intent(&["View", "Design"]))
        .expect("sets named intent");
    edit.set_optional_content_default_intent(&intent(&["Design"]))
        .expect("sets default intent");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_configuration_intent("Light")
            .expect("named"),
        intent(&["View", "Design"])
    );
    assert_eq!(
        doc.optional_content_configuration_intent("Dark")
            .expect("other named"),
        intent(&["View", "Design"])
    );
    assert_eq!(
        doc.optional_content_default_intent().expect("default"),
        intent(&["Design"])
    );
    let configs = doc.optional_content_configurations().expect("configs");
    assert_eq!(configs.len(), 2);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].on, vec![ObjectId::new(4, 0)]);
    assert_eq!(configs[1].name, "Dark");
    assert_eq!(configs[1].off, vec![ObjectId::new(5, 0)]);

    let Object::Dictionary(properties) = doc.get_object(ObjectId::new(6, 0)).expect("properties")
    else {
        panic!("properties is a dictionary");
    };
    assert_eq!(
        properties.get(b"D"),
        Some(&Object::Reference(ObjectId::new(9, 0))),
        "indirect /D kept"
    );
    assert_eq!(
        properties.get(b"Configs"),
        Some(&Object::Reference(ObjectId::new(10, 0))),
        "indirect /Configs kept"
    );
    assert!(
        properties.get(b"Keep").is_some(),
        "other /OCProperties keys kept"
    );
    let Object::Array(configs) = doc.get_object(ObjectId::new(10, 0)).expect("configs array")
    else {
        panic!("configs is an array");
    };
    assert_eq!(
        configs,
        vec![
            Object::Reference(ObjectId::new(7, 0)),
            Object::Reference(ObjectId::new(8, 0))
        ]
    );
    let Object::Dictionary(light) = doc.get_object(ObjectId::new(7, 0)).expect("config") else {
        panic!("config is a dictionary");
    };
    assert!(light.get(b"Creator").is_some(), "other config keys kept");
    assert!(light.get(b"BaseState").is_some());
    assert_eq!(
        light.get(b"Intent"),
        Some(&Object::Array(vec![
            Object::Name(b"View".to_vec()),
            Object::Name(b"Design".to_vec())
        ]))
    );
    let Object::Dictionary(default) = doc.get_object(ObjectId::new(9, 0)).expect("default") else {
        panic!("default is a dictionary");
    };
    assert_eq!(
        default.get(b"Intent"),
        Some(&Object::Name(b"Design".to_vec())),
        "a single intent is written as a name"
    );
    assert!(default.get(b"Creator").is_some(), "other /D keys kept");

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    clear
        .clear_optional_content_configuration_intent("Light")
        .expect("clears named intent");
    clear
        .clear_optional_content_default_intent()
        .expect("clears default intent");
    let saved = clear.save_incremental().expect("saves clear");
    let doc = Document::open(&saved[..]).expect("reopens clear");
    assert_eq!(
        doc.optional_content_configuration_intent("Light")
            .expect("cleared named"),
        intent(&["View"])
    );
    assert_eq!(
        doc.optional_content_configuration_intent("Dark")
            .expect("other named"),
        intent(&["View", "Design"])
    );
    assert_eq!(
        doc.optional_content_default_intent()
            .expect("cleared default"),
        intent(&["View"])
    );
    let Object::Dictionary(light) = doc.get_object(ObjectId::new(7, 0)).expect("config") else {
        panic!("config is a dictionary");
    };
    assert!(light.get(b"Intent").is_none(), "named /Intent removed");
    assert!(light.get(b"Creator").is_some(), "other config keys kept");
    let Object::Dictionary(default) = doc.get_object(ObjectId::new(9, 0)).expect("default") else {
        panic!("default is a dictionary");
    };
    assert!(default.get(b"Intent").is_none(), "default /Intent removed");
    assert!(default.get(b"Creator").is_some(), "other /D keys kept");
    assert_eq!(
        doc.optional_content_configurations()
            .expect("configs")
            .len(),
        2
    );
}

#[test]
fn default_intent_creation_and_direct_configuration_writes() {
    let no_default = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /OCGs [5 0 R] /Configs [6 0 R] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Name (Only) /BaseState /ON /Intent /Design >>".into(),
    ]);
    let doc = Document::open(&no_default[..]).expect("opens");
    assert_eq!(
        doc.optional_content_default_intent().expect("absent"),
        intent(&["View"])
    );
    let mut edit = MutableDocument::new(Document::open(&no_default[..]).expect("opens"));
    edit.set_optional_content_default_intent(&intent(&["View", "All"]))
        .expect("creates default intent");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_default_intent().expect("created"),
        intent(&["View", "All"])
    );
    assert_eq!(
        doc.optional_content_configuration_intent("Only")
            .expect("named"),
        intent(&["Design"])
    );
    let Object::Dictionary(properties) = doc.get_object(ObjectId::new(4, 0)).expect("properties")
    else {
        panic!("properties is a dictionary");
    };
    let Some(Object::Dictionary(default)) = properties.get(b"D") else {
        panic!("default created");
    };
    assert!(
        default.get(b"BaseState").is_some(),
        "default /BaseState created"
    );
    assert!(properties.get(b"OCGs").is_some() && properties.get(b"Configs").is_some());

    let direct = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /D << /BaseState /ON /Intent /All >> /Configs [<< /Name (Light) /Intent /Design /Keep 7 >>] >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&direct[..]).expect("opens"));
    edit.set_optional_content_configuration_intent("Light", &intent(&["All"]))
        .expect("direct config");
    edit.set_optional_content_default_intent(&intent(&["Design"]))
        .expect("direct default");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_configuration_intent("Light")
            .expect("named"),
        intent(&["All"])
    );
    assert_eq!(
        doc.optional_content_default_intent().expect("default"),
        intent(&["Design"])
    );
}

#[test]
fn malformed_and_oversized_intents_are_refused() {
    for entry in [
        "/Intent (View)",
        "/Intent /Unknown",
        "/Intent []",
        "/Intent [/View 42]",
        "/Intent [/View null]",
    ] {
        let doc = Document::open(&with_default(entry)[..]).expect("opens");
        let err = doc
            .optional_content_default_intent()
            .expect_err("malformed default intent");
        assert!(matches!(err, Error::Malformed { .. }), "{entry}: {err:?}");
    }
    let doc = Document::open(&with_named("/Intent [33 /View]")[..]).expect("opens");
    let err = doc
        .optional_content_configuration_intent("Bad")
        .expect_err("malformed named intent");
    assert!(matches!(err, Error::Malformed { .. }), "{err:?}");

    let long = format!("/Intent /{}", "A".repeat(4097));
    let doc = Document::open(&with_default(&long)[..]).expect("opens");
    let err = doc
        .optional_content_default_intent()
        .expect_err("long intent name");
    assert!(matches!(err, Error::TooMany { limit: 4096, .. }), "{err:?}");
    let items = vec!["/View"; 4097].join(" ");
    let many = format!("/Intent [{items}]");
    let doc = Document::open(&with_default(&many)[..]).expect("opens");
    let err = doc
        .optional_content_default_intent()
        .expect_err("too many intent names");
    assert!(
        matches!(
            err,
            Error::TooMany {
                what: "an optional content configuration /Intent array entries",
                limit: 4096
            }
        ),
        "{err:?}"
    );

    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    let err = edit
        .set_optional_content_configuration_intent("", &intent(&["View"]))
        .expect_err("empty config name");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let err = edit
        .clear_optional_content_configuration_intent("Missing")
        .expect_err("unknown config name");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let err = edit
        .set_optional_content_configuration_intent("Missing", &intent(&["View"]))
        .expect_err("unknown config set");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    for bad in [
        intent(&[]),
        intent(&["Unknown"]),
        intent(&[""]),
        intent(&["Vi\0ew"]),
    ] {
        let err = edit
            .set_optional_content_configuration_intent("Light", &bad)
            .expect_err("invalid named intent");
        assert!(
            matches!(err, Error::Form { .. } | Error::Malformed { .. }),
            "{bad:?}: {err:?}"
        );
        let err = edit
            .set_optional_content_default_intent(&bad)
            .expect_err("invalid default intent");
        assert!(
            matches!(err, Error::Form { .. } | Error::Malformed { .. }),
            "{bad:?}: {err:?}"
        );
    }
    let long_name = "A".repeat(4097);
    let err = edit
        .set_optional_content_configuration_intent("Light", &intent(&[long_name.as_str()]))
        .expect_err("overlong intent name");
    assert!(matches!(err, Error::TooMany { limit: 4096, .. }), "{err:?}");
    let many_names: Vec<&str> = vec!["View"; 4097];
    let err = edit
        .set_optional_content_configuration_intent("Light", &intent(&many_names))
        .expect_err("too many intent names");
    assert!(
        matches!(
            err,
            Error::TooMany {
                what: "an optional content configuration /Intent array entries",
                limit: 4096
            }
        ),
        "{err:?}"
    );
    let saved = edit.save_incremental().expect("saves unchanged");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_default_intent().expect("default"),
        intent(&["All"])
    );
    assert_eq!(
        doc.optional_content_configuration_intent("Light")
            .expect("named"),
        intent(&["Design"])
    );
    assert_eq!(
        doc.optional_content_configuration_intent("Dark")
            .expect("other named"),
        intent(&["View", "Design"])
    );

    let no_properties = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&no_properties[..]).expect("opens"));
    let err = edit
        .set_optional_content_default_intent(&intent(&["View"]))
        .expect_err("no properties write");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let err = edit
        .clear_optional_content_default_intent()
        .expect_err("no properties clear");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
}
