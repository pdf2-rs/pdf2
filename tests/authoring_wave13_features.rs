use pdf2::{
    CheckboxFieldSpec, ChoiceFieldSpec, ChoiceOption, Document, FieldKind, FieldValue,
    MutableDocument, RadioGroupSpec, RadioOption, Rect, TextFieldSpec,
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

fn plain_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ])
}

fn form_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /Rect [0 0 50 20] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (B) /Rect [0 40 50 60] >>",
        "<< /Fields [5 0 R 6 0 R] /CO [5 0 R 6 0 R] >>",
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn rect() -> Rect {
    Rect::new(10.0, 10.0, 110.0, 30.0)
}

#[test]
fn text_field_creation_generates_acroform_appearance_and_round_trips() {
    let base = plain_pdf();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.add_text_field(
        0,
        rect(),
        &TextFieldSpec {
            name: "Name".into(),
            value: Some("Hello".into()),
            tooltip: Some("Your name".into()),
            multiline: true,
            read_only: true,
            max_length: Some(40),
            ..TextFieldSpec::default()
        },
    )
    .expect("adds");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Name").expect("reads").expect("exists");
    assert_eq!(field.kind, FieldKind::Text);
    assert_eq!(field.value, Some(FieldValue::Text("Hello".into())));
    assert!(field.is_multiline() && field.is_read_only());
    assert_eq!(field.default_appearance.as_deref(), Some("/Helv 12 Tf 0 g"));
    assert_eq!(field.max_length(&doc).expect("max"), Some(40));
    assert_eq!(field.widgets.len(), 1);
    assert!(field.widgets[0].dict.get(b"AP").is_some());
    assert_eq!(doc.page_annotation_details(0).expect("annots").len(), 1);
    let catalog = doc.catalog_dict().expect("catalog");
    let acro_id = catalog
        .get(b"AcroForm")
        .and_then(pdf2::Object::as_reference)
        .expect("indirect /AcroForm");
    let acro = doc
        .get_object(acro_id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("acroform");
    assert!(acro.get(b"DR").is_some() && acro.get(b"DA").is_some());
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.add_text_field(
        0,
        rect(),
        &TextFieldSpec {
            name: "Name".into(),
            value: Some("Hello".into()),
            ..TextFieldSpec::default()
        },
    )
    .expect("adds");
    let mut edit = MutableDocument::new(reopened(edit));
    edit.set_text("Name", "Changed", Some(false))
        .expect("fills");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Name").expect("reads").expect("exists");
    assert_eq!(field.value, Some(FieldValue::Text("Changed".into())));
}

#[test]
fn text_field_creation_refuses_invalid_names_rects_and_duplicates_atomically() {
    let mut edit = MutableDocument::new(Document::open(form_pdf()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    for spec in [
        TextFieldSpec {
            name: String::new(),
            ..TextFieldSpec::default()
        },
        TextFieldSpec {
            name: "A.B".into(),
            ..TextFieldSpec::default()
        },
        TextFieldSpec {
            name: "A".into(),
            ..TextFieldSpec::default()
        },
        TextFieldSpec {
            name: "New".into(),
            max_length: Some(0),
            ..TextFieldSpec::default()
        },
    ] {
        assert!(edit.add_text_field(0, rect(), &spec).is_err());
    }
    assert!(
        edit.add_text_field(
            1,
            rect(),
            &TextFieldSpec {
                name: "N".into(),
                ..TextFieldSpec::default()
            }
        )
        .is_err()
    );
    assert!(
        edit.add_text_field(
            0,
            Rect::new(0.0, 0.0, 0.0, 10.0),
            &TextFieldSpec {
                name: "N".into(),
                ..TextFieldSpec::default()
            }
        )
        .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn choice_field_creation_writes_options_selection_and_flags() {
    let base = plain_pdf();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.add_choice_field(
        0,
        rect(),
        &ChoiceFieldSpec {
            name: "Pick".into(),
            options: vec![
                ChoiceOption {
                    export: "a".into(),
                    display: "Alpha".into(),
                },
                ChoiceOption {
                    export: "b".into(),
                    display: "Beta".into(),
                },
            ],
            selected: vec!["b".into()],
            combo: true,
            multi_select: false,
            editable: false,
            ..ChoiceFieldSpec::default()
        },
    )
    .expect("adds");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Pick").expect("reads").expect("exists");
    assert_eq!(field.kind, FieldKind::Choice);
    assert!(field.is_combo() && !field.is_multi_select() && !field.is_editable());
    assert_eq!(field.value, Some(FieldValue::Text("b".into())));
    assert_eq!(field.selected_indices(&doc).expect("indices"), vec![1]);
    assert_eq!(
        field.choices(&doc).expect("choices"),
        vec![
            ChoiceOption {
                export: "a".into(),
                display: "Alpha".into()
            },
            ChoiceOption {
                export: "b".into(),
                display: "Beta".into()
            },
        ]
    );
    assert!(field.widgets[0].dict.get(b"AP").is_some());

    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.add_choice_field(
            0,
            rect(),
            &ChoiceFieldSpec {
                name: "Bad".into(),
                options: vec![ChoiceOption {
                    export: "a".into(),
                    display: "A".into()
                }],
                editable: true,
                ..ChoiceFieldSpec::default()
            },
        )
        .is_err()
    );
    assert!(
        edit.add_choice_field(
            0,
            rect(),
            &ChoiceFieldSpec {
                name: "Bad".into(),
                options: vec![],
                ..ChoiceFieldSpec::default()
            },
        )
        .is_err()
    );
    assert!(
        edit.add_choice_field(
            0,
            rect(),
            &ChoiceFieldSpec {
                name: "Bad".into(),
                options: vec![
                    ChoiceOption {
                        export: "a".into(),
                        display: "A".into()
                    },
                    ChoiceOption {
                        export: "a".into(),
                        display: "B".into()
                    },
                ],
                ..ChoiceFieldSpec::default()
            },
        )
        .is_err()
    );
    assert!(
        edit.add_choice_field(
            0,
            rect(),
            &ChoiceFieldSpec {
                name: "Bad".into(),
                options: vec![ChoiceOption {
                    export: "a".into(),
                    display: "A".into()
                }],
                selected: vec!["missing".into()],
                ..ChoiceFieldSpec::default()
            },
        )
        .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn checkbox_field_creation_builds_off_and_export_states() {
    let base = plain_pdf();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.add_checkbox_field(
        0,
        rect(),
        &CheckboxFieldSpec {
            name: "Agree".into(),
            export_value: "Yes".into(),
            checked: true,
            tooltip: Some("Agree?".into()),
            ..CheckboxFieldSpec::default()
        },
    )
    .expect("adds");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Agree").expect("reads").expect("exists");
    assert_eq!(field.kind, FieldKind::Button);
    assert_eq!(field.value, Some(FieldValue::Name("Yes".into())));
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(pdf2::Object::as_dict)
        .and_then(|ap| ap.get(b"N"))
        .and_then(pdf2::Object::as_dict)
        .expect("state dictionary");
    assert!(ap.get(b"Off").is_some() && ap.get(b"Yes").is_some());

    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.add_checkbox_field(
        0,
        rect(),
        &CheckboxFieldSpec {
            name: "Agree".into(),
            checked: false,
            ..CheckboxFieldSpec::default()
        },
    )
    .expect("adds");
    let mut edit = MutableDocument::new(reopened(edit));
    edit.set_button("Agree", "Yes").expect("checks");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Agree").expect("reads").expect("exists");
    assert_eq!(field.value, Some(FieldValue::Name("Yes".into())));
    assert_eq!(
        field.widgets[0].dict.get(b"AS"),
        Some(&pdf2::Object::name("Yes"))
    );

    let mut edit = MutableDocument::new(Document::open(plain_pdf()).expect("opens"));
    assert!(
        edit.add_checkbox_field(
            0,
            rect(),
            &CheckboxFieldSpec {
                name: "Bad".into(),
                export_value: "Off".into(),
                ..CheckboxFieldSpec::default()
            },
        )
        .is_err()
    );
}

#[test]
fn radio_group_creation_builds_kids_and_selects_a_state() {
    let base = plain_pdf();
    let spec = RadioGroupSpec {
        name: "Color".into(),
        options: vec![
            RadioOption {
                rect: Rect::new(10.0, 10.0, 30.0, 30.0),
                export_value: "Red".into(),
            },
            RadioOption {
                rect: Rect::new(40.0, 10.0, 60.0, 30.0),
                export_value: "Blue".into(),
            },
        ],
        selected: Some("Blue".into()),
        ..RadioGroupSpec::default()
    };
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let parent_id = edit.add_radio_group(0, &spec).expect("adds");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Color").expect("reads").expect("exists");
    assert_eq!(field.kind, FieldKind::Button);
    assert_eq!(field.widgets.len(), 2);
    assert_eq!(field.value, Some(FieldValue::Name("Blue".into())));
    assert_eq!(
        field.widgets[0].dict.get(b"AS"),
        Some(&pdf2::Object::name("Off"))
    );
    assert_eq!(
        field.widgets[1].dict.get(b"AS"),
        Some(&pdf2::Object::name("Blue"))
    );
    assert_eq!(doc.page_annotation_details(0).expect("annots").len(), 2);
    let parent = doc
        .get_object(parent_id)
        .expect("parent")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(
        parent
            .get(b"Ff")
            .and_then(pdf2::Object::as_integer)
            .is_some_and(|flags| flags & (1 << 16) != 0)
    );

    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.add_radio_group(0, &spec).expect("adds");
    let mut edit = MutableDocument::new(reopened(edit));
    edit.set_button("Color", "Red").expect("selects");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Color").expect("reads").expect("exists");
    assert_eq!(field.value, Some(FieldValue::Name("Red".into())));
    assert_eq!(
        field.widgets[0].dict.get(b"AS"),
        Some(&pdf2::Object::name("Red"))
    );
    assert_eq!(
        field.widgets[1].dict.get(b"AS"),
        Some(&pdf2::Object::name("Off"))
    );

    let mut edit = MutableDocument::new(Document::open(plain_pdf()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.add_radio_group(
            0,
            &RadioGroupSpec {
                name: "Empty".into(),
                ..RadioGroupSpec::default()
            }
        )
        .is_err()
    );
    assert!(
        edit.add_radio_group(
            0,
            &RadioGroupSpec {
                name: "Dup".into(),
                options: vec![
                    RadioOption {
                        rect: Rect::new(0.0, 0.0, 10.0, 10.0),
                        export_value: "A".into()
                    },
                    RadioOption {
                        rect: Rect::new(10.0, 0.0, 20.0, 10.0),
                        export_value: "A".into()
                    },
                ],
                ..RadioGroupSpec::default()
            },
        )
        .is_err()
    );
    assert!(
        edit.add_radio_group(
            0,
            &RadioGroupSpec {
                name: "Bad".into(),
                options: vec![RadioOption {
                    rect: Rect::new(0.0, 0.0, 10.0, 10.0),
                    export_value: "A".into()
                }],
                selected: Some("Missing".into()),
                ..RadioGroupSpec::default()
            },
        )
        .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn remove_form_field_unlinks_widgets_fields_and_calculation_order() {
    let mut edit = MutableDocument::new(Document::open(form_pdf()).expect("opens"));
    edit.remove_form_field("A").expect("removes");
    let doc = reopened(edit);
    let names: Vec<String> = pdf2::fields(&doc)
        .expect("fields")
        .into_iter()
        .map(|field| field.name)
        .collect();
    assert_eq!(names, vec!["B".to_owned()]);
    assert_eq!(doc.page_annotation_details(0).expect("annots").len(), 1);
    assert_eq!(
        doc.form_calculation_order().expect("co"),
        vec!["B".to_owned()]
    );

    // A field added and removed in the same overlay leaves no trace.
    let mut edit = MutableDocument::new(Document::open(plain_pdf()).expect("opens"));
    edit.add_text_field(
        0,
        rect(),
        &TextFieldSpec {
            name: "Temp".into(),
            ..TextFieldSpec::default()
        },
    )
    .expect("adds");
    edit.remove_form_field("Temp").expect("removes");
    let doc = reopened(edit);
    assert!(pdf2::fields(&doc).expect("fields").is_empty());
    assert!(doc.page_annotation_details(0).expect("annots").is_empty());

    let mut edit = MutableDocument::new(Document::open(plain_pdf()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(edit.remove_form_field("Missing").is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before);
}
