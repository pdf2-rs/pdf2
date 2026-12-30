use pdf2::{
    AnnotationIconFit, Document, Error, MutableDocument, Object, ObjectId, WidgetAppearanceEntries,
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

const FORM: &str =
    "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 3 >>\nstream\nq Q\nendstream";

fn base_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /Rect [10 10 80 40] /MK << /R 90 /BC [1 0 0] /BG [0 1 0] /CA (Base) /TP 2 /RC (Roll) /IF << /SW /B /S /A /A [0.25 0.75] /FB true >> /I 6 0 R /RI 7 0 R /IX 8 0 R >> >>",
        "<< /Type /Annot /Subtype /Widget /Rect [10 50 80 80] >>",
        FORM,
        FORM,
        FORM,
    ])
}

fn annotations_pdf(first_mk: &str, second_extra: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        first_mk,
        second_extra,
        FORM,
        FORM,
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn mk_of(document: &Document, id: u32) -> Option<pdf2::Dictionary> {
    let dict = document
        .get_object(ObjectId::new(id, 0))
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    dict.get(b"MK").and_then(Object::as_dict).cloned()
}

#[test]
fn reads_widget_mk_entries_in_annots_order() {
    let document = Document::open(base_pdf()).expect("opens");
    let entries = document.page_annotation_mk_entries(0).expect("reads");
    assert_eq!(
        entries,
        vec![
            Some(WidgetAppearanceEntries {
                caption_position: Some(2),
                icon_fit: Some(AnnotationIconFit {
                    scale_when: Some("B".into()),
                    scale_type: Some("A".into()),
                    alignment: Some("0.25 0.75".into()),
                    fit_bounds: Some(true),
                }),
                rollover_caption: Some("Roll".into()),
                down_caption: None,
                normal_icon: Some(ObjectId::new(6, 0)),
                rollover_icon: Some(ObjectId::new(7, 0)),
                down_icon: Some(ObjectId::new(8, 0)),
            }),
            None,
        ]
    );
    let base = document
        .page_annotation_appearance_characteristics(0)
        .expect("base reads");
    assert_eq!(base[0].as_ref().expect("mk").rotation, Some(90));
    assert_eq!(
        base[0].as_ref().expect("mk").caption.as_deref(),
        Some("Base")
    );
    assert_eq!(base[1], None);
}

#[test]
fn authors_round_trips_and_preserves_base_mk_entries() {
    let entries = WidgetAppearanceEntries {
        caption_position: Some(6),
        icon_fit: Some(AnnotationIconFit {
            scale_when: Some("S".into()),
            scale_type: Some("P".into()),
            alignment: Some("0.5 0.5".into()),
            fit_bounds: Some(false),
        }),
        rollover_caption: Some("Hover".into()),
        down_caption: Some("Press".into()),
        normal_icon: Some(ObjectId::new(6, 0)),
        rollover_icon: Some(ObjectId::new(7, 0)),
        down_icon: Some(ObjectId::new(8, 0)),
    };
    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    edit.set_page_annotation_mk_entries(0, 0, Some(&entries))
        .expect("writes");
    edit.set_page_annotation_mk_entries(0, 1, Some(&WidgetAppearanceEntries::default()))
        .expect("writes empty");
    let document = reopened(edit);
    let read = document.page_annotation_mk_entries(0).expect("reads");
    assert_eq!(read, vec![Some(entries), None]);

    let mk = mk_of(&document, 4).expect("/MK");
    assert_eq!(mk.get(b"R"), Some(&Object::Integer(90)));
    assert!(matches!(mk.get(b"CA"), Some(Object::String(_))));
    assert!(mk.get(b"BC").is_some());
    assert!(mk.get(b"BG").is_some());
    let base = document
        .page_annotation_appearance_characteristics(0)
        .expect("base reads");
    assert_eq!(base[0].as_ref().expect("mk").rotation, Some(90));
    assert_eq!(
        base[0].as_ref().expect("mk").background_color,
        Some(vec![0.0, 1.0, 0.0])
    );
    assert_eq!(
        base[0].as_ref().expect("mk").caption.as_deref(),
        Some("Base")
    );

    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    edit.set_page_annotation_mk_entries(0, 0, None)
        .expect("clears modeled entries");
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_mk_entries(0).expect("reads"),
        vec![Some(WidgetAppearanceEntries::default()), None]
    );
    let mk = mk_of(&document, 4).expect("/MK");
    assert_eq!(mk.get(b"R"), Some(&Object::Integer(90)));
    assert!(mk.get(b"CA").is_some());
    for key in [b"TP".as_slice(), b"IF", b"RC", b"AC", b"I", b"RI", b"IX"] {
        assert!(mk.get(key).is_none(), "modeled key {key:?} remains");
    }

    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    let only_icon = WidgetAppearanceEntries {
        normal_icon: Some(ObjectId::new(6, 0)),
        ..WidgetAppearanceEntries::default()
    };
    edit.set_page_annotation_mk_entries(0, 1, Some(&only_icon))
        .expect("sets icon");
    edit.set_page_annotation_mk_entries(0, 1, None)
        .expect("clears icon");
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_mk_entries(0).expect("reads")[1],
        None
    );
    assert!(mk_of(&document, 5).is_none());
}

#[test]
fn reads_refuse_invalid_mk_types_and_ranges() {
    let cases: [(&str, &str); 11] = [
        ("<< /TP 7 >>", "tp above range"),
        ("<< /TP -1 >>", "tp negative"),
        ("<< /TP 1.5 >>", "tp real"),
        ("<< /TP /Top >>", "tp name"),
        ("<< /RC 3 >>", "rc non-string"),
        ("<< /IF (x) >>", "if non-dictionary"),
        ("<< /IF << /SW /Z >> >>", "if sw unknown"),
        ("<< /IF << /S /Z >> >>", "if s unknown"),
        ("<< /IF << /A [0.5] >> >>", "if a short"),
        ("<< /IF << /A [0.5 1.5] >> >>", "if a range"),
        ("<< /IF << /FB 1 >> >>", "if fb non-bool"),
    ];
    for (mk, label) in cases {
        let body = format!("<< /Type /Annot /Subtype /Widget /Rect [10 10 80 40] /MK {mk} >>");
        let document = Document::open(annotations_pdf(&body, "null")).expect("opens");
        let result = document.page_annotation_mk_entries(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{label}: got {result:?}"
        );
    }

    for (icon, label) in [
        ("/I 6", "direct integer icon"),
        ("/I 4 0 R", "reference to non-stream icon"),
        ("/RI (x)", "string icon"),
    ] {
        let body =
            format!("<< /Type /Annot /Subtype /Widget /Rect [10 10 80 40] /MK << {icon} >> >>");
        let document = Document::open(annotations_pdf(&body, "null")).expect("opens");
        let result = document.page_annotation_mk_entries(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{label}: got {result:?}"
        );
    }

    let long = "a".repeat(4097);
    let body =
        format!("<< /Type /Annot /Subtype /Widget /Rect [10 10 80 40] /MK << /RC ({long}) >> >>");
    let document = Document::open(annotations_pdf(&body, "null")).expect("opens");
    assert!(matches!(
        document.page_annotation_mk_entries(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn authoring_refuses_invalid_values_before_mutating() {
    let invalid_entries = [
        WidgetAppearanceEntries {
            caption_position: Some(7),
            ..WidgetAppearanceEntries::default()
        },
        WidgetAppearanceEntries {
            caption_position: Some(-1),
            ..WidgetAppearanceEntries::default()
        },
        WidgetAppearanceEntries {
            icon_fit: Some(AnnotationIconFit {
                scale_when: Some("Z".into()),
                ..AnnotationIconFit::default()
            }),
            ..WidgetAppearanceEntries::default()
        },
        WidgetAppearanceEntries {
            icon_fit: Some(AnnotationIconFit {
                alignment: Some("0.5".into()),
                ..AnnotationIconFit::default()
            }),
            ..WidgetAppearanceEntries::default()
        },
        WidgetAppearanceEntries {
            icon_fit: Some(AnnotationIconFit {
                alignment: Some("0 1.5".into()),
                ..AnnotationIconFit::default()
            }),
            ..WidgetAppearanceEntries::default()
        },
        WidgetAppearanceEntries {
            normal_icon: Some(ObjectId::new(99, 0)),
            ..WidgetAppearanceEntries::default()
        },
        WidgetAppearanceEntries {
            rollover_icon: Some(ObjectId::new(5, 0)),
            ..WidgetAppearanceEntries::default()
        },
    ];
    for entries in &invalid_entries {
        let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
        assert!(
            edit.set_page_annotation_mk_entries(0, 1, Some(entries))
                .is_err()
        );
        let document = reopened(edit);
        assert_eq!(
            document.page_annotation_mk_entries(0).expect("reads")[1],
            None
        );
        assert!(mk_of(&document, 5).is_none());
    }

    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    let long = WidgetAppearanceEntries {
        down_caption: Some("a".repeat(4097)),
        ..WidgetAppearanceEntries::default()
    };
    assert!(matches!(
        edit.set_page_annotation_mk_entries(0, 1, Some(&long)),
        Err(Error::TooMany { .. })
    ));
    assert!(
        edit.set_page_annotation_mk_entries(0, 9, Some(&WidgetAppearanceEntries::default()))
            .is_err()
    );
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_mk_entries(0).expect("reads")[1],
        None
    );
}

#[test]
fn mk_and_icon_fit_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let first_mk =
        format!("<< /Type /Annot /Subtype /Widget /Rect [10 10 80 40] /MK << /TP 2{extras} >> >>");
    let bytes = annotations_pdf(
        &first_mk,
        "<< /Type /Annot /Subtype /Widget /Rect [10 50 80 80] >>",
    );
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_mk_entries(0),
        Err(Error::TooMany { .. })
    ));

    let first_mk = format!(
        "<< /Type /Annot /Subtype /Widget /Rect [10 10 80 40] /MK << /IF << /SW /B{extras} >> >> >>"
    );
    let bytes = annotations_pdf(
        &first_mk,
        "<< /Type /Annot /Subtype /Widget /Rect [10 50 80 80] >>",
    );
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_mk_entries(0),
        Err(Error::TooMany { .. })
    ));
}
