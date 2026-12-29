//! Optional-content group `/Usage` dictionaries (8.11.4.4): reading, authoring,
//! clearing, preservation of unrelated group keys and bounded refusals.

use pdf2::{
    Dictionary, Document, MutableDocument, Object, ObjectId, OptionalContentCreatorInfo,
    OptionalContentUsage, OptionalContentUsageState,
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

fn usage_pdf(usage: Option<&str>) -> Vec<u8> {
    let group = match usage {
        Some(usage) => {
            format!("<< /Type /OCG /Name (Existing) /Intent /Design /Custom (keep me) {usage} >>")
        }
        None => "<< /Type /OCG /Name (Existing) /Intent /Design /Custom (keep me) >>".to_string(),
    };
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_string(),
        group,
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".to_string(),
    ])
}

fn group_dict(document: &Document, id: ObjectId) -> Dictionary {
    document
        .get_object(id)
        .expect("group object")
        .as_dict()
        .cloned()
        .expect("group dictionary")
}

fn assert_group_keys_preserved(document: &Document) {
    let dict = group_dict(document, ObjectId::new(4, 0));
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(&b"OCG"[..])
    );
    match dict.get(b"Name") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "Existing"),
        other => panic!("group name was not preserved: {other:?}"),
    }
    assert_eq!(
        dict.get(b"Intent").and_then(Object::as_name),
        Some(&b"Design"[..])
    );
    match dict.get(b"Custom") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "keep me"),
        other => panic!("custom key was not preserved: {other:?}"),
    }
}

#[test]
fn usage_reads_full_dictionary_defaults_and_absence() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Full) /Usage << /View << /ViewState /OFF >> /Print << /PrintState /ON >> /Export << /ExportState /OFF >> /CreatorInfo << /Creator (Author App) /Producer (PDF Maker) /CreationDate (D:20261229120000Z) >> /Language (en-US) /PageElement (Figure 1) >> >>".into(),
        "<< /Type /OCG /Name (CreatorOnly) /Usage << /CreatorInfo << /Creator (Only Creator) >> >> >>".into(),
        "<< /Type /OCG /Name (NoUsage) >>".into(),
        "<< /OCGs [4 0 R 5 0 R 6 0 R] /D << /BaseState /ON /ON [4 0 R 5 0 R 6 0 R] >> >>".into(),
    ]);
    let document = Document::open(pdf).expect("opens");

    let full = document
        .optional_content_group_usage(ObjectId::new(4, 0))
        .expect("read full")
        .expect("usage present");
    assert_eq!(
        full,
        OptionalContentUsage {
            view_state: OptionalContentUsageState::Off,
            print_state: OptionalContentUsageState::On,
            export_state: OptionalContentUsageState::Off,
            creator_info: Some(OptionalContentCreatorInfo {
                creator: "Author App".into(),
                producer: Some("PDF Maker".into()),
                creation_date: Some("D:20261229120000Z".into()),
            }),
            language: Some("en-US".into()),
            page_element: Some("Figure 1".into()),
        }
    );

    let minimal = document
        .optional_content_group_usage(ObjectId::new(5, 0))
        .expect("read minimal")
        .expect("usage present");
    assert_eq!(minimal.view_state, OptionalContentUsageState::On);
    assert_eq!(minimal.print_state, OptionalContentUsageState::On);
    assert_eq!(minimal.export_state, OptionalContentUsageState::On);
    assert_eq!(
        minimal.creator_info,
        Some(OptionalContentCreatorInfo {
            creator: "Only Creator".into(),
            producer: None,
            creation_date: None,
        })
    );
    assert_eq!(minimal.language, None);
    assert_eq!(minimal.page_element, None);

    assert_eq!(
        document
            .optional_content_group_usage(ObjectId::new(6, 0))
            .expect("read absent"),
        None
    );
    assert!(
        document
            .optional_content_group_usage(ObjectId::new(99, 0))
            .is_err(),
        "an undeclared group is refused"
    );

    let content = document
        .optional_content()
        .expect("read content")
        .expect("properties");
    assert!(!content.groups[0].visible_by_default, "View OFF hides");
    assert!(content.groups[1].visible_by_default, "default View ON");
    assert!(content.groups[2].visible_by_default);
}

#[test]
fn usage_authoring_round_trips_preserves_keys_and_clears() {
    let source = usage_pdf(None);
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    let full = OptionalContentUsage {
        view_state: OptionalContentUsageState::Off,
        print_state: OptionalContentUsageState::On,
        export_state: OptionalContentUsageState::Off,
        creator_info: Some(OptionalContentCreatorInfo {
            creator: "Author App".into(),
            producer: Some("PDF Maker".into()),
            creation_date: Some("D:20261229120000Z".into()),
        }),
        language: Some("en-US".into()),
        page_element: Some("Figure 1".into()),
    };
    edit.set_optional_content_group_usage(ObjectId::new(4, 0), Some(&full))
        .expect("set usage");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .optional_content_group_usage(ObjectId::new(4, 0))
            .expect("read back"),
        Some(full)
    );
    assert_group_keys_preserved(&reopened);
    let content = reopened
        .optional_content()
        .expect("content")
        .expect("properties");
    assert!(
        !content.groups[0].visible_by_default,
        "authored View OFF hides"
    );

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_optional_content_group_usage(ObjectId::new(4, 0), None)
        .expect("clear usage");
    let cleared = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&cleared[..]).expect("reopen clear");
    assert_eq!(
        reopened
            .optional_content_group_usage(ObjectId::new(4, 0))
            .expect("read cleared"),
        None
    );
    assert_group_keys_preserved(&reopened);
    let content = reopened
        .optional_content()
        .expect("content")
        .expect("properties");
    assert!(
        content.groups[0].visible_by_default,
        "clearing View OFF restores default visibility"
    );

    let non_view = OptionalContentUsage {
        view_state: OptionalContentUsageState::On,
        print_state: OptionalContentUsageState::Off,
        export_state: OptionalContentUsageState::Off,
        creator_info: None,
        language: Some("fr".into()),
        page_element: None,
    };
    let mut edit = MutableDocument::new(Document::open(&cleared[..]).expect("reopen"));
    edit.set_optional_content_group_usage(ObjectId::new(4, 0), Some(&non_view))
        .expect("set non-view usage");
    let saved = edit.save_incremental().expect("save non-view");
    let reopened = Document::open(&saved[..]).expect("reopen non-view");
    assert_eq!(
        reopened
            .optional_content_group_usage(ObjectId::new(4, 0))
            .expect("read non-view"),
        Some(non_view)
    );
    assert_group_keys_preserved(&reopened);
    let content = reopened
        .optional_content()
        .expect("content")
        .expect("properties");
    assert!(
        content.groups[0].visible_by_default,
        "Print/Export OFF do not hide content from viewing applications"
    );
}

#[test]
fn usage_authoring_refuses_unknown_group_and_oversized_text_atomically() {
    let mut edit = MutableDocument::new(Document::open(usage_pdf(None)).expect("opens"));
    let before = edit.save_incremental().expect("baseline");
    let usage = OptionalContentUsage::default();
    assert!(
        edit.set_optional_content_group_usage(ObjectId::new(99, 0), Some(&usage))
            .is_err(),
        "unknown group refused"
    );
    let oversized = OptionalContentUsage {
        language: Some("a".repeat(4097)),
        ..OptionalContentUsage::default()
    };
    assert!(
        edit.set_optional_content_group_usage(ObjectId::new(4, 0), Some(&oversized))
            .is_err(),
        "oversized language refused"
    );
    let oversized_creator = OptionalContentUsage {
        creator_info: Some(OptionalContentCreatorInfo {
            creator: "c".repeat(4097),
            producer: None,
            creation_date: None,
        }),
        ..OptionalContentUsage::default()
    };
    assert!(
        edit.set_optional_content_group_usage(ObjectId::new(4, 0), Some(&oversized_creator))
            .is_err(),
        "oversized creator refused"
    );
    let after = edit.save_incremental().expect("unchanged");
    assert_eq!(before, after, "refusals leave the document unchanged");
}

#[test]
fn usage_reading_refuses_malformed_entries_and_oversized_text() {
    let mut results: Vec<(&str, Vec<u8>)> = Vec::new();
    for (label, entry) in [
        ("usage not a dictionary", "/Usage 42"),
        ("view not a dictionary", "/Usage << /View 5 >>"),
        (
            "malformed view state",
            "/Usage << /View << /ViewState /MAYBE >> >>",
        ),
        (
            "non-name print state",
            "/Usage << /Print << /PrintState 1 >> >>",
        ),
        (
            "string export state",
            "/Usage << /Export << /ExportState (OFF) >> >>",
        ),
        (
            "creator info without creator",
            "/Usage << /CreatorInfo << /Producer (No Creator) >> >>",
        ),
        (
            "creator not a string",
            "/Usage << /CreatorInfo << /Creator 7 >> >>",
        ),
        ("language not a string", "/Usage << /Language 3 >>"),
        (
            "page element not a string",
            "/Usage << /PageElement /Body >>",
        ),
        (
            "creator info not a dictionary",
            "/Usage << /CreatorInfo (x) >>",
        ),
    ] {
        results.push((label, usage_pdf(Some(entry))));
    }
    let long = "a".repeat(5000);
    results.push((
        "oversized language",
        usage_pdf(Some(&format!("/Usage << /Language ({long}) >>"))),
    ));
    results.push((
        "oversized creator",
        usage_pdf(Some(&format!(
            "/Usage << /CreatorInfo << /Creator ({long}) >> >>"
        ))),
    ));
    for (label, pdf) in results {
        let document = Document::open(pdf).expect("opens");
        assert!(
            document
                .optional_content_group_usage(ObjectId::new(4, 0))
                .is_err(),
            "{label} must be refused"
        );
        assert!(
            document.optional_content().is_ok(),
            "{label} must not break the lenient default configuration read"
        );
    }
}
