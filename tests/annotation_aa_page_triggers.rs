use pdf2::{
    Action, AnnotationAdditionalActions, AnnotationPageEventActions, Destination, DestinationKind,
    Document, MutableDocument, Object, ObjectId,
};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn base_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /Contents (keep) /AA 8 0 R >>",
        "<< /Type /Annot /Subtype /Widget /Rect [60 10 160 30] /T (Field) /FT /Tx >>",
        "<< /S /URI /URI (https://example.com/e) >>",
        "<< /S /URI /URI (https://example.com/z) >>",
        "<< /E 6 0 R /X 6 0 R /Z 7 0 R >>",
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn aa(edit: &MutableDocument, annotation: ObjectId) -> Option<pdf2::Dictionary> {
    let object = edit.get_object(annotation).expect("annotation");
    let dict = object.as_dict().expect("annotation dictionary");
    match dict.get(b"AA") {
        Some(Object::Dictionary(aa)) => Some(aa.clone()),
        Some(_) => panic!("expected a direct /AA dictionary"),
        None => None,
    }
}

fn page_events() -> AnnotationPageEventActions {
    AnnotationPageEventActions {
        page_open: Some(Action::Uri("https://example.com/open".into()).into()),
        page_close: Some(
            Action::GoTo(Destination {
                page: Some(0),
                page_ref: Some(ObjectId::new(3, 0)),
                kind: DestinationKind::Fit,
            })
            .into(),
        ),
        page_visible: Some(
            Action::Hide {
                fields: vec!["Field".into()],
                hidden: false,
            }
            .into(),
        ),
        page_invisible: Some(Action::Named("NextPage".into()).into()),
    }
}

#[test]
fn page_event_actions_round_trip_and_preserve_other_triggers() {
    let base = base_pdf();
    let doc = Document::open(base.clone()).expect("opens");
    let initial = AnnotationAdditionalActions {
        enter: Some(Action::Uri("https://example.com/e".into()).into()),
        exit: Some(Action::Uri("https://example.com/e".into()).into()),
        ..AnnotationAdditionalActions::default()
    };
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![Some(initial), None]
    );
    assert_eq!(
        doc.page_annotation_page_event_actions(0).expect("reads"),
        vec![Some(AnnotationPageEventActions::default()), None]
    );

    let events = page_events();
    let only_open = AnnotationPageEventActions {
        page_open: Some(Action::Uri("https://example.com/open".into()).into()),
        ..AnnotationPageEventActions::default()
    };
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_page_event_actions(0, 0, &events)
        .expect("sets page events");
    edit.set_page_annotation_page_event_actions(0, 1, &only_open)
        .expect("sets page events on widget");

    // The model readers see the page events and the preserved E/X triggers.
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_page_event_actions(0).expect("reads"),
        vec![Some(events.clone()), Some(only_open.clone())]
    );
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![
            Some(AnnotationAdditionalActions {
                enter: Some(Action::Uri("https://example.com/e".into()).into()),
                exit: Some(Action::Uri("https://example.com/e".into()).into()),
                ..AnnotationAdditionalActions::default()
            }),
            Some(AnnotationAdditionalActions::default()),
        ]
    );
    let details = doc.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
    assert_eq!(details[1].subtype, "Widget");

    // The raw dictionaries keep the pre-existing /AA triggers, the unknown
    // `/Z` entry and unrelated annotation keys.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_page_event_actions(0, 0, &events)
        .expect("sets");
    edit.set_page_annotation_page_event_actions(0, 1, &only_open)
        .expect("sets");
    let raw = aa(&edit, ObjectId::new(4, 0)).expect("AA");
    for key in [b"E".as_slice(), b"X", b"Z", b"PO", b"PC", b"PV", b"PI"] {
        assert!(
            raw.contains_key(key),
            "missing /{}",
            String::from_utf8_lossy(key)
        );
    }
    let widget_aa = aa(&edit, ObjectId::new(5, 0)).expect("AA");
    assert!(widget_aa.contains_key(b"PO"));
    assert!(!widget_aa.contains_key(b"E"));

    // Clearing the page events leaves the other triggers and keys untouched.
    edit.clear_page_annotation_page_event_actions(0, 0)
        .expect("clears");
    edit.clear_page_annotation_page_event_actions(0, 1)
        .expect("clears");
    let raw = aa(&edit, ObjectId::new(4, 0)).expect("AA remains");
    assert!(raw.contains_key(b"E"));
    assert!(raw.contains_key(b"X"));
    assert!(raw.contains_key(b"Z"));
    for key in [b"PO".as_slice(), b"PC", b"PV", b"PI"] {
        assert!(!raw.contains_key(key));
    }
    assert!(aa(&edit, ObjectId::new(5, 0)).is_none());

    // An all-None struct removes only the page-event triggers.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_page_event_actions(0, 0, &events)
        .expect("sets");
    edit.set_page_annotation_page_event_actions(0, 0, &AnnotationPageEventActions::default())
        .expect("clears page events");
    let raw = aa(&edit, ObjectId::new(4, 0)).expect("AA remains");
    assert!(raw.contains_key(b"E"));
    assert!(raw.contains_key(b"X"));
    assert!(raw.contains_key(b"Z"));
    assert!(!raw.contains_key(b"PO"));

    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_page_event_actions(0).expect("reads"),
        vec![Some(AnnotationPageEventActions::default()), None]
    );
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![
            Some(AnnotationAdditionalActions {
                enter: Some(Action::Uri("https://example.com/e".into()).into()),
                exit: Some(Action::Uri("https://example.com/e".into()).into()),
                ..AnnotationAdditionalActions::default()
            }),
            None,
        ]
    );
    let details = doc.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
}

#[test]
fn page_event_actions_refuse_before_changes() {
    let base = base_pdf();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    let bad_destination = AnnotationPageEventActions {
        page_open: Some(
            Action::GoTo(Destination {
                page: Some(9),
                page_ref: None,
                kind: DestinationKind::Fit,
            })
            .into(),
        ),
        ..AnnotationPageEventActions::default()
    };
    assert!(
        edit.set_page_annotation_page_event_actions(0, 0, &bad_destination)
            .is_err()
    );
    let unsupported = AnnotationPageEventActions {
        page_visible: Some(Action::Other("javascript").into()),
        ..AnnotationPageEventActions::default()
    };
    assert!(
        edit.set_page_annotation_page_event_actions(0, 0, &unsupported)
            .is_err()
    );
    let oversized_fields = AnnotationPageEventActions {
        page_close: Some(
            Action::Hide {
                fields: vec![String::from("Field"); 4097],
                hidden: true,
            }
            .into(),
        ),
        ..AnnotationPageEventActions::default()
    };
    assert!(
        edit.set_page_annotation_page_event_actions(0, 0, &oversized_fields)
            .is_err()
    );
    let oversized_text = AnnotationPageEventActions {
        page_invisible: Some(Action::Uri("x".repeat(4097)).into()),
        ..AnnotationPageEventActions::default()
    };
    assert!(
        edit.set_page_annotation_page_event_actions(0, 0, &oversized_text)
            .is_err()
    );
    let valid = page_events();
    assert!(
        edit.set_page_annotation_page_event_actions(0, 9, &valid)
            .is_err()
    );
    assert!(
        edit.set_page_annotation_page_event_actions(9, 0, &valid)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn page_event_actions_refuse_non_annotation_targets() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] >>",
        "(not-an-annotation)",
    ]);
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let events = AnnotationPageEventActions::default();
    assert!(
        edit.set_page_annotation_page_event_actions(0, 1, &events)
            .is_err()
    );
    assert!(edit.clear_page_annotation_page_event_actions(0, 1).is_err());
    assert!(
        edit.set_page_annotation_page_event_actions(0, 2, &events)
            .is_err()
    );
    assert!(edit.clear_page_annotation_page_event_actions(0, 2).is_err());
}

fn entry_aa_pdf(entries: usize) -> Vec<u8> {
    let mut annotation =
        String::from("<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /AA <<");
    for index in 0..entries {
        annotation.push_str(&format!(" /K{index} 0"));
    }
    annotation.push_str(" >> >>");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        &annotation,
    ])
}

#[test]
fn page_event_actions_validate_dictionaries_and_caps() {
    // A non-dictionary /AA and a non-dictionary trigger are refused.
    let non_dict_aa = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /AA 5 >>",
        "17",
    ]);
    let doc = Document::open(non_dict_aa).expect("opens");
    assert!(doc.page_annotation_page_event_actions(0).is_err());

    let non_dict_trigger = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /AA << /PO 5 >> >>",
    ]);
    let doc = Document::open(non_dict_trigger).expect("opens");
    assert!(doc.page_annotation_page_event_actions(0).is_err());

    // The reader accepts 4096 /AA entries and refuses 4097.
    let doc = Document::open(entry_aa_pdf(4096)).expect("opens");
    assert_eq!(
        doc.page_annotation_page_event_actions(0).expect("reads"),
        vec![Some(AnnotationPageEventActions::default())]
    );
    let doc = Document::open(entry_aa_pdf(4097)).expect("opens");
    assert!(doc.page_annotation_page_event_actions(0).is_err());

    // Writing four page events preserves the existing entries: 4092 of them
    // fit exactly in the 4096-entry cap, 4093 overflow and are refused before
    // anything changes.
    let events = page_events();
    let mut edit = MutableDocument::new(Document::open(entry_aa_pdf(4093)).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_page_event_actions(0, 0, &events)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);

    let mut edit = MutableDocument::new(Document::open(entry_aa_pdf(4092)).expect("opens"));
    edit.set_page_annotation_page_event_actions(0, 0, &events)
        .expect("fits");
    let merged = aa(&edit, ObjectId::new(4, 0)).expect("AA");
    assert_eq!(merged.len(), 4096);
    assert!(merged.contains_key(b"PO"));
    assert!(merged.contains_key(b"PC"));
    assert!(merged.contains_key(b"PV"));
    assert!(merged.contains_key(b"PI"));
}
