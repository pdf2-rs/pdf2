use pdf2::{
    Action, Destination, DestinationKind, Document, Error, FieldAdditionalActions, MutableDocument,
    ObjectId, OptionalContentBaseState, OptionalContentDefault, WidgetAppearance,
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

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn form_base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /Rect [0 0 50 20] /MK << /TP 1 >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (B) /Rect [0 40 50 60] >>",
        "<< /Fields [5 0 R 6 0 R] /NeedAppearances true >>",
    ])
}

fn field_actions() -> FieldAdditionalActions {
    FieldAdditionalActions {
        keystroke: Some(Action::Uri("https://example.com/keystroke".into())),
        format: Some(Action::Named("Print".into())),
        validate: Some(Action::Hide {
            fields: vec!["A".into()],
            hidden: true,
        }),
        calculate: Some(Action::GoTo(Destination {
            page: Some(0),
            page_ref: Some(ObjectId::new(3, 0)),
            kind: DestinationKind::Fit,
        })),
    }
}

#[test]
fn field_additional_actions_round_trip_clear_and_refuse_atomically() {
    let base = form_base();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(doc.field_additional_actions("A").expect("reads"), None);
    assert!(doc.field_additional_actions("Missing").is_err());

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_field_additional_actions("A", &field_actions())
        .expect("writes");
    let doc = reopened(edit);
    let read = doc
        .field_additional_actions("A")
        .expect("reads")
        .expect("present");
    assert_eq!(read, field_actions());
    assert_eq!(doc.field_additional_actions("B").expect("reads"), None);

    // An unmodelled action is refused before the field changes.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_field_additional_actions("A", &field_actions())
        .expect("writes");
    let before = edit.save_incremental().expect("saves");
    let bad = FieldAdditionalActions {
        validate: Some(Action::Other("other")),
        ..FieldAdditionalActions::default()
    };
    assert!(edit.set_field_additional_actions("A", &bad).is_err());
    let out_of_range = FieldAdditionalActions {
        calculate: Some(Action::GoTo(Destination {
            page: Some(9),
            page_ref: None,
            kind: DestinationKind::Fit,
        })),
        ..FieldAdditionalActions::default()
    };
    assert!(
        edit.set_field_additional_actions("A", &out_of_range)
            .is_err()
    );
    assert!(edit.set_field_additional_actions("Missing", &bad).is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before);

    // Clearing removes only that field's /AA.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_field_additional_actions("A", &field_actions())
        .expect("writes");
    edit.clear_field_additional_actions("A").expect("clears");
    let doc = reopened(edit);
    assert_eq!(doc.field_additional_actions("A").expect("reads"), None);
}

#[test]
fn form_calculation_order_round_trips_clears_and_refuses() {
    let base = form_base();
    let doc = Document::open(base.clone()).expect("opens");
    assert!(doc.form_calculation_order().expect("reads").is_empty());

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_form_calculation_order(&["B", "A"])
        .expect("writes");
    let doc = reopened(edit);
    assert_eq!(
        doc.form_calculation_order().expect("reads"),
        vec!["B".to_owned(), "A".to_owned()]
    );
    // The /AcroForm dictionary keeps its other entries.
    let acro = doc
        .get_object(ObjectId::new(7, 0))
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert_eq!(
        acro.get(b"NeedAppearances"),
        Some(&pdf2::Object::Boolean(true))
    );

    // Duplicate names, unknown fields and out-of-range names are refused.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(edit.set_form_calculation_order(&["A", "A"]).is_err());
    assert!(edit.set_form_calculation_order(&["Missing"]).is_err());
    assert!(edit.set_form_calculation_order(&["B", "Missing"]).is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before);

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_form_calculation_order(&["A"]).expect("writes");
    edit.clear_form_calculation_order().expect("clears");
    let doc = reopened(edit);
    assert!(doc.form_calculation_order().expect("reads").is_empty());
    let acro = doc
        .get_object(ObjectId::new(7, 0))
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert_eq!(acro.get(b"CO"), None);
}

#[test]
fn form_calculation_order_refuses_more_than_4096_inline_entries() {
    let entries = "5 0 R ".repeat(4097);
    let acro = format!("<< /Fields [5 0 R 6 0 R] /CO [{entries}] >>");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /Rect [0 0 50 20] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (B) /Rect [0 40 50 60] >>",
        acro.as_str(),
    ]);
    let doc = Document::open(bytes).expect("opens");
    let error = doc
        .form_calculation_order()
        .expect_err("oversized inline /CO");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "the /AcroForm /CO array",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn form_calculation_order_refuses_more_than_4096_indirect_entries() {
    let entries = "5 0 R ".repeat(4097);
    let co = format!("[{entries}]");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /Rect [0 0 50 20] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (B) /Rect [0 40 50 60] >>",
        "<< /Fields [5 0 R 6 0 R] /CO 8 0 R >>",
        co.as_str(),
    ]);
    let doc = Document::open(bytes).expect("opens");
    let error = doc
        .form_calculation_order()
        .expect_err("oversized indirect /CO");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "the /AcroForm /CO array",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn widget_appearance_round_trips_preserves_mk_and_refuses_atomically() {
    let base = form_base();
    let doc = Document::open(base.clone()).expect("opens");
    let initial = doc.form_field_appearances().expect("reads");
    assert_eq!(initial.len(), 2);
    assert_eq!(initial[0].name, "A");
    assert_eq!(initial[0].widgets.len(), 1);
    assert_eq!(initial[0].widgets[0], WidgetAppearance::default());
    assert_eq!(initial[1].name, "B");
    assert_eq!(initial[1].widgets, vec![WidgetAppearance::default()]);

    let appearance = WidgetAppearance {
        background: Some([0.25, 0.5, 0.75]),
        border: Some([0.0, 0.0, 1.0]),
        rotation: 90,
        caption: Some("Press me".into()),
    };
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_field_widget_appearance("A", 0, &appearance)
        .expect("writes");
    let doc = reopened(edit);
    let read = doc.form_field_appearances().expect("reads");
    assert_eq!(read[0].widgets[0], appearance);
    assert_eq!(read[1].widgets[0], WidgetAppearance::default());
    // The widget's other /MK entry (/TP) is preserved.
    let widget = doc
        .get_object(ObjectId::new(5, 0))
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    let mk = widget
        .get(b"MK")
        .and_then(pdf2::Object::as_dict)
        .expect("/MK");
    assert_eq!(mk.get(b"TP"), Some(&pdf2::Object::Integer(1)));

    // Invalid rotation, colour and widget index are refused before writing.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    let bad_rotation = WidgetAppearance {
        rotation: 45,
        ..WidgetAppearance::default()
    };
    assert!(
        edit.set_field_widget_appearance("A", 0, &bad_rotation)
            .is_err()
    );
    let bad_color = WidgetAppearance {
        background: Some([0.0, f64::NAN, 0.0]),
        ..WidgetAppearance::default()
    };
    assert!(
        edit.set_field_widget_appearance("A", 0, &bad_color)
            .is_err()
    );
    let out_of_range_color = WidgetAppearance {
        border: Some([0.0, 1.5, 0.0]),
        ..WidgetAppearance::default()
    };
    assert!(
        edit.set_field_widget_appearance("A", 0, &out_of_range_color)
            .is_err()
    );
    assert!(
        edit.set_field_widget_appearance("A", 1, &appearance)
            .is_err()
    );
    assert!(
        edit.set_field_widget_appearance("Missing", 0, &appearance)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_field_widget_appearance("A", 0, &appearance)
        .expect("writes");
    edit.clear_field_widget_appearance("A", 0).expect("clears");
    let doc = reopened(edit);
    assert_eq!(
        doc.form_field_appearances().expect("reads")[0].widgets[0],
        WidgetAppearance::default()
    );
}

fn optional_content_base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /OCGs [5 0 R 6 0 R] /D << /Name (Initial) /BaseState /ON /ON [5 0 R] /OFF [6 0 R] /Order [5 0 R 6 0 R] >> >>",
        "<< /Type /OCG /Name (Layer A) >>",
        "<< /Type /OCG /Name (Layer B) >>",
    ])
}

#[test]
fn optional_content_default_authoring_round_trips_and_refuses_atomically() {
    let base = optional_content_base();
    let doc = Document::open(base.clone()).expect("opens");
    let initial = doc.optional_content().expect("reads").expect("present");
    assert_eq!(initial.base_state, OptionalContentBaseState::On);
    assert_eq!(initial.groups[0].id, ObjectId::new(5, 0));
    assert_eq!(initial.groups[1].id, ObjectId::new(6, 0));

    let config = OptionalContentDefault {
        base_state: OptionalContentBaseState::Off,
        on: vec![ObjectId::new(6, 0)],
        off: vec![ObjectId::new(5, 0)],
    };
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_optional_content_default(&config).expect("writes");
    let doc = reopened(edit);
    let read = doc.optional_content().expect("reads").expect("present");
    assert_eq!(read.base_state, OptionalContentBaseState::Off);
    assert_eq!(read.on, vec![ObjectId::new(6, 0)]);
    assert_eq!(read.off, vec![ObjectId::new(5, 0)]);
    assert!(!read.groups[0].visible_by_default);
    assert!(read.groups[1].visible_by_default);
    // Other /OCProperties and /D entries are preserved.
    let properties = doc
        .get_object(ObjectId::new(4, 0))
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    let config_dict = properties
        .get(b"D")
        .and_then(pdf2::Object::as_dict)
        .expect("/D");
    assert!(config_dict.get(b"Name").is_some());
    assert!(config_dict.get(b"Order").is_some());

    // Unknown ids, duplicates, overlaps and empty lists are refused.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    let unknown = OptionalContentDefault {
        base_state: OptionalContentBaseState::On,
        on: vec![ObjectId::new(99, 0)],
        off: Vec::new(),
    };
    assert!(edit.set_optional_content_default(&unknown).is_err());
    let duplicate = OptionalContentDefault {
        base_state: OptionalContentBaseState::On,
        on: vec![ObjectId::new(5, 0), ObjectId::new(5, 0)],
        off: Vec::new(),
    };
    assert!(edit.set_optional_content_default(&duplicate).is_err());
    let overlap = OptionalContentDefault {
        base_state: OptionalContentBaseState::On,
        on: vec![ObjectId::new(5, 0)],
        off: vec![ObjectId::new(5, 0)],
    };
    assert!(edit.set_optional_content_default(&overlap).is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before);

    // An empty configuration resets to the explicit base state.
    let reset = OptionalContentDefault {
        base_state: OptionalContentBaseState::Unchanged,
        on: Vec::new(),
        off: Vec::new(),
    };
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_optional_content_default(&reset).expect("writes");
    let doc = reopened(edit);
    let read = doc.optional_content().expect("reads").expect("present");
    assert_eq!(read.base_state, OptionalContentBaseState::Unchanged);
    assert!(read.on.is_empty());
    assert!(read.off.is_empty());
}
