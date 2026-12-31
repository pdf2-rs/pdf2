use pdf2::{
    Action, ActionDetail, AnnotationAdditionalActions, AnnotationPageEventActions, Destination,
    DestinationKind, Document, MutableDocument, Object, ObjectId,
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
        "<< /S /URI /URI (https://example.com/page) >>",
        "<< /S /URI /URI (https://example.com/pointer) >>",
        "<< /PO 6 0 R /PC 6 0 R /PV 6 0 R /PI 6 0 R /E 7 0 R /X 7 0 R /Z 7 0 R >>",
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

fn pointer_actions() -> AnnotationAdditionalActions {
    AnnotationAdditionalActions {
        enter: Some(Action::Uri("https://example.com/enter".into()).into()),
        exit: Some(
            Action::GoTo(Destination {
                page: Some(0),
                page_ref: Some(ObjectId::new(3, 0)),
                kind: DestinationKind::Fit,
            })
            .into(),
        ),
        mouse_down: Some(
            Action::Hide {
                fields: vec!["Field".into()],
                hidden: false,
            }
            .into(),
        ),
        mouse_up: Some(Action::Named("NextPage".into()).into()),
        focus: Some(Action::Uri("https://example.com/focus".into()).into()),
        blur: Some(
            Action::Hide {
                fields: vec!["Field".into()],
                hidden: true,
            }
            .into(),
        ),
    }
}

fn page_events() -> AnnotationPageEventActions {
    let uri: ActionDetail = Action::Uri("https://example.com/page".into()).into();
    AnnotationPageEventActions {
        page_open: Some(uri.clone()),
        page_close: Some(uri.clone()),
        page_visible: Some(uri.clone()),
        page_invisible: Some(uri),
    }
}

#[test]
fn pointer_actions_round_trip_and_preserve_page_triggers() {
    let base = base_pdf();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_page_event_actions(0).expect("reads"),
        vec![Some(page_events()), None]
    );
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![
            Some(AnnotationAdditionalActions {
                enter: Some(Action::Uri("https://example.com/pointer".into()).into()),
                exit: Some(Action::Uri("https://example.com/pointer".into()).into()),
                ..AnnotationAdditionalActions::default()
            }),
            None,
        ]
    );

    let general = AnnotationAdditionalActions {
        focus: None,
        blur: None,
        ..pointer_actions()
    };
    let widget = pointer_actions();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_additional_actions(0, 0, &general)
        .expect("sets general");
    edit.set_page_annotation_additional_actions(0, 1, &widget)
        .expect("sets widget");

    // The model readers see the new pointer triggers and the preserved page
    // events for the first annotation, and the widget triggers for the second.
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_page_event_actions(0).expect("reads"),
        vec![
            Some(page_events()),
            Some(AnnotationPageEventActions::default())
        ]
    );
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![Some(general.clone()), Some(widget.clone())]
    );
    let details = doc.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
    assert_eq!(details[1].subtype, "Widget");

    // The raw dictionary keeps the page-event triggers and the unknown `/Z`
    // entry alongside the new pointer triggers.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_additional_actions(0, 0, &general)
        .expect("sets");
    let raw = aa(&edit, ObjectId::new(4, 0)).expect("AA");
    for key in [
        b"PO".as_slice(),
        b"PC",
        b"PV",
        b"PI",
        b"Z",
        b"E",
        b"X",
        b"D",
        b"U",
    ] {
        assert!(
            raw.contains_key(key),
            "missing /{}",
            String::from_utf8_lossy(key)
        );
    }
    assert!(!raw.contains_key(b"Fo"));
    assert!(!raw.contains_key(b"Bl"));

    // Clearing the pointer triggers preserves the page events and unknown
    // keys; clearing an annotation with only pointer triggers removes `/AA`.
    edit.set_page_annotation_additional_actions(0, 1, &widget)
        .expect("sets widget");
    edit.clear_page_annotation_additional_actions(0, 0)
        .expect("clears");
    edit.clear_page_annotation_additional_actions(0, 1)
        .expect("clears");
    let raw = aa(&edit, ObjectId::new(4, 0)).expect("AA remains");
    for key in [b"PO".as_slice(), b"PC", b"PV", b"PI", b"Z"] {
        assert!(
            raw.contains_key(key),
            "missing /{}",
            String::from_utf8_lossy(key)
        );
    }
    for key in [b"E".as_slice(), b"X", b"D", b"U", b"Fo", b"Bl"] {
        assert!(!raw.contains_key(key));
    }
    assert!(aa(&edit, ObjectId::new(5, 0)).is_none());

    // An all-None struct removes only the pointer triggers.
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.set_page_annotation_additional_actions(0, 0, &general)
        .expect("sets");
    edit.set_page_annotation_additional_actions(0, 0, &AnnotationAdditionalActions::default())
        .expect("clears pointer triggers");
    let raw = aa(&edit, ObjectId::new(4, 0)).expect("AA remains");
    assert!(raw.contains_key(b"PO"));
    assert!(raw.contains_key(b"Z"));
    for key in [b"E".as_slice(), b"X", b"D", b"U", b"Fo", b"Bl"] {
        assert!(!raw.contains_key(key));
    }
}

#[test]
fn pointer_actions_refuse_before_changes() {
    let base = base_pdf();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    let focus_only = AnnotationAdditionalActions {
        focus: Some(Action::Uri("https://example.com/focus".into()).into()),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 0, &focus_only)
            .is_err()
    );
    let bad_destination = AnnotationAdditionalActions {
        enter: Some(
            Action::GoTo(Destination {
                page: Some(9),
                page_ref: None,
                kind: DestinationKind::Fit,
            })
            .into(),
        ),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &bad_destination)
            .is_err()
    );
    let unsupported = AnnotationAdditionalActions {
        mouse_down: Some(Action::Other("javascript").into()),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &unsupported)
            .is_err()
    );
    let oversized_fields = AnnotationAdditionalActions {
        enter: Some(
            Action::Hide {
                fields: vec![String::from("Field"); 4097],
                hidden: true,
            }
            .into(),
        ),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &oversized_fields)
            .is_err()
    );
    let oversized_text = AnnotationAdditionalActions {
        blur: Some(Action::Uri("x".repeat(4097)).into()),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &oversized_text)
            .is_err()
    );
    let valid = pointer_actions();
    assert!(
        edit.set_page_annotation_additional_actions(0, 9, &valid)
            .is_err()
    );
    assert!(
        edit.set_page_annotation_additional_actions(9, 0, &valid)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);

    // A non-dictionary /AA is refused before the annotation changes.
    let non_dict_aa = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /AA 5 >>",
        "17",
    ]);
    let mut edit = MutableDocument::new(Document::open(non_dict_aa).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_additional_actions(0, 0, &valid)
            .is_err()
    );
    assert!(edit.clear_page_annotation_additional_actions(0, 0).is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before);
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
fn pointer_actions_validate_dictionaries_and_caps() {
    // Writing four pointer triggers preserves the existing entries: 4092 of
    // them fit exactly in the 4096-entry cap, 4093 overflow and are refused
    // before anything changes.
    let general = AnnotationAdditionalActions {
        focus: None,
        blur: None,
        ..pointer_actions()
    };
    let mut edit = MutableDocument::new(Document::open(entry_aa_pdf(4093)).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_additional_actions(0, 0, &general)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);

    let mut edit = MutableDocument::new(Document::open(entry_aa_pdf(4092)).expect("opens"));
    edit.set_page_annotation_additional_actions(0, 0, &general)
        .expect("fits");
    let merged = aa(&edit, ObjectId::new(4, 0)).expect("AA");
    assert_eq!(merged.len(), 4096);
    for key in [b"E".as_slice(), b"X", b"D", b"U"] {
        assert!(merged.contains_key(key));
    }
    assert!(!merged.contains_key(b"Fo"));
    assert!(!merged.contains_key(b"Bl"));
}
