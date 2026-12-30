//! Annotation `/ExData` dictionaries: reading, authoring, clearing, malformed
//! input and bounds.

use pdf2::{
    AnnotationExData, AnnotationExDataValue, Document, Error, MAX_EXDATA_ENTRIES, MutableDocument,
};

fn pdf_owned(objects: &[String]) -> Vec<u8> {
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

fn pdf(objects: &[&str]) -> Vec<u8> {
    pdf_owned(
        &objects
            .iter()
            .map(|body| (*body).to_owned())
            .collect::<Vec<_>>(),
    )
}

fn with_annotation(exdata: &str, extra: &str) -> Vec<u8> {
    pdf_owned(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        format!(
            "<< /Type /Annot /Subtype /Geospatial /Rect [0 0 10 10] /ExData {exdata} {extra} >>"
        ),
    ])
}

#[test]
fn reads_exdata_in_annotation_order_and_resolves_shallow() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>",
        "<< /Type /Annot /Subtype /Geospatial /Rect [0 0 10 10] /ExData << /Type /ExData /Subtype /Geospatial /Name /UTM /Text (zone 32) /Count -3 /Scale 1.5 /Active true >> >>",
        "<< /Type /Annot /Subtype /Markup3D /Rect [10 10 20 20] /ExData 8 0 R >>",
        "<< /Type /Annot /Subtype /Text /Rect [20 20 30 30] >>",
        "<< /Type /Annot /Subtype /Text /Rect [30 30 40 40] /ExData null >>",
        "<< /Type /ExData /Subtype /Markup3D /Model /IndirectName /Mode 10 0 R >>",
        "<< /IndirectName >>",
        "42",
    ]);
    let document = Document::open(bytes).expect("opens");
    let data = document.page_annotation_exdata(0).expect("exdata");
    assert_eq!(
        data,
        vec![
            Some(AnnotationExData {
                type_name: Some("ExData".into()),
                subtype: Some("Geospatial".into()),
                entries: vec![
                    ("Name".into(), AnnotationExDataValue::Name("UTM".into())),
                    ("Text".into(), AnnotationExDataValue::Text("zone 32".into())),
                    ("Count".into(), AnnotationExDataValue::Integer(-3)),
                    ("Scale".into(), AnnotationExDataValue::Real(1.5)),
                    ("Active".into(), AnnotationExDataValue::Boolean(true)),
                ],
            }),
            Some(AnnotationExData {
                type_name: Some("ExData".into()),
                subtype: Some("Markup3D".into()),
                entries: vec![
                    (
                        "Model".into(),
                        AnnotationExDataValue::Name("IndirectName".into())
                    ),
                    ("Mode".into(), AnnotationExDataValue::Integer(42)),
                ],
            }),
            None,
            None,
        ]
    );
}

#[test]
fn authored_exdata_round_trips_clear_and_preserve_other_keys() {
    let source = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Markup3D /Rect [0 0 10 10] /Contents (keep) /NM (note-1) /Custom 7 >>",
    ]);
    let authored = AnnotationExData {
        type_name: Some("ExData".into()),
        subtype: Some("Markup3D".into()),
        entries: vec![
            (
                "Model".into(),
                AnnotationExDataValue::Name("Model/3D".into()),
            ),
            (
                "Label".into(),
                AnnotationExDataValue::Text("line one (v2) / ok".into()),
            ),
            ("Layer".into(), AnnotationExDataValue::Integer(-42)),
            ("Scale".into(), AnnotationExDataValue::Real(0.25)),
            ("Visible".into(), AnnotationExDataValue::Boolean(false)),
        ],
    };
    let mut edit = MutableDocument::new(Document::open(source).expect("opens"));
    edit.set_page_annotation_exdata(0, 0, Some(&authored))
        .expect("set exdata");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_exdata(0).expect("read exdata"),
        vec![Some(authored.clone())]
    );
    let annotation = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dictionary");
    assert_eq!(
        annotation.get(b"Contents"),
        Some(&pdf2::Object::string("keep"))
    );
    assert_eq!(annotation.get(b"NM"), Some(&pdf2::Object::string("note-1")));
    assert_eq!(annotation.get(b"Custom"), Some(&pdf2::Object::Integer(7)));
    assert_eq!(
        reopened.annotations().expect("annotations")[0].1.subtype,
        "Markup3D"
    );

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_page_annotation_exdata(0, 0, None)
        .expect("clear exdata");
    let cleared = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&cleared[..]).expect("reopen cleared");
    assert_eq!(
        reopened.page_annotation_exdata(0).expect("cleared exdata"),
        vec![None]
    );
    let annotation = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dictionary");
    assert!(!annotation.contains_key(b"ExData"), "/ExData is removed");
    assert_eq!(
        annotation.get(b"Contents"),
        Some(&pdf2::Object::string("keep"))
    );
    assert_eq!(annotation.get(b"Custom"), Some(&pdf2::Object::Integer(7)));
}

#[test]
fn malformed_exdata_and_values_are_refused() {
    let cases = [
        with_annotation("(not-a-dict)", ""),
        with_annotation("<< /Type 5 >>", ""),
        with_annotation("<< /Subtype 5 >>", ""),
        with_annotation("<< /Value [1 2] >>", ""),
        with_annotation("<< /Value << /Nested true >> >>", ""),
        with_annotation("<< /Value null >>", ""),
        with_annotation("<< /Value 9 0 R >>", ""),
    ];
    for bytes in cases {
        let document = Document::open(bytes).expect("opens");
        let error = document
            .page_annotation_exdata(0)
            .expect_err("malformed /ExData is refused");
        assert!(
            matches!(error, Error::Malformed { .. } | Error::TooMany { .. }),
            "unexpected error: {error:?}"
        );
    }
}

#[test]
fn entry_cap_applies_to_read_and_write() {
    let make_dict = |count: usize| {
        let mut dict = String::from("<< /Type /ExData");
        for index in 0..count {
            dict.push_str(&format!(" /K{index} {index}"));
        }
        dict.push_str(" >>");
        dict
    };
    let document =
        Document::open(with_annotation(&make_dict(MAX_EXDATA_ENTRIES - 1), "")).expect("opens");
    let read = document.page_annotation_exdata(0).expect("at cap");
    assert_eq!(
        read[0].as_ref().expect("data").entries.len(),
        MAX_EXDATA_ENTRIES - 1
    );

    let document =
        Document::open(with_annotation(&make_dict(MAX_EXDATA_ENTRIES), "")).expect("opens");
    assert!(matches!(
        document.page_annotation_exdata(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let entries = |count: usize| {
        (0..count)
            .map(|index| {
                (
                    format!("K{index}"),
                    AnnotationExDataValue::Integer(index as i64),
                )
            })
            .collect::<Vec<_>>()
    };
    let source = with_annotation("<< >>", "");
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    let data = AnnotationExData {
        type_name: Some("ExData".into()),
        subtype: None,
        entries: entries(MAX_EXDATA_ENTRIES),
    };
    assert!(matches!(
        edit.set_page_annotation_exdata(0, 0, Some(&data)),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let data = AnnotationExData {
        type_name: None,
        subtype: None,
        entries: entries(MAX_EXDATA_ENTRIES),
    };
    edit.set_page_annotation_exdata(0, 0, Some(&data))
        .expect("total at cap writes");
}

#[test]
fn name_and_text_caps_are_enforced_on_read_and_write() {
    let long_name = "a".repeat(4097);
    let overlong_text = format!("({})", "b".repeat(4097));
    let cases = [
        with_annotation(&format!("<< /Value /{long_name} >>"), ""),
        with_annotation(&format!("<< /{long_name} 1 >>"), ""),
        with_annotation(&format!("<< /Value {overlong_text} >>"), ""),
        with_annotation(&format!("<< /Type /{long_name} >>"), ""),
    ];
    for bytes in cases {
        let document = Document::open(bytes).expect("opens");
        assert!(matches!(
            document.page_annotation_exdata(0),
            Err(Error::TooMany { .. })
        ));
    }

    let source = with_annotation("<< >>", "");
    let mutate = |data: AnnotationExData| {
        let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
        let result = edit.set_page_annotation_exdata(0, 0, Some(&data));
        result.map(|()| edit.save_incremental().expect("unaffected save"))
    };
    assert!(matches!(
        mutate(AnnotationExData {
            type_name: None,
            subtype: None,
            entries: vec![("V".into(), AnnotationExDataValue::Name(long_name.clone()))],
        }),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        mutate(AnnotationExData {
            type_name: None,
            subtype: None,
            entries: vec![("V".into(), AnnotationExDataValue::Text("c".repeat(4097)))],
        }),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        mutate(AnnotationExData {
            type_name: Some(long_name),
            subtype: None,
            entries: Vec::new(),
        }),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn validation_happens_before_any_mutation() {
    let source = with_annotation("<< /Type /Old /Keep (before) >>", "/Contents (keep)");
    let original = Document::open(&source[..]).expect("opens");
    let before = original.page_annotation_exdata(0).expect("before");
    let invalid = [
        AnnotationExData {
            type_name: Some("ExData".into()),
            subtype: None,
            entries: vec![("R".into(), AnnotationExDataValue::Real(f64::NAN))],
        },
        AnnotationExData {
            type_name: None,
            subtype: None,
            entries: vec![
                ("Dup".into(), AnnotationExDataValue::Integer(1)),
                ("Dup".into(), AnnotationExDataValue::Integer(2)),
            ],
        },
        AnnotationExData {
            type_name: None,
            subtype: None,
            entries: vec![("Type".into(), AnnotationExDataValue::Name("X".into()))],
        },
        AnnotationExData {
            type_name: None,
            subtype: None,
            entries: vec![(String::new(), AnnotationExDataValue::Boolean(true))],
        },
        AnnotationExData {
            type_name: None,
            subtype: None,
            entries: vec![("N".into(), AnnotationExDataValue::Name(String::new()))],
        },
    ];
    for data in invalid {
        let mut edit = MutableDocument::new(Document::open(&source[..]).expect("reopen"));
        assert!(
            edit.set_page_annotation_exdata(0, 0, Some(&data)).is_err(),
            "invalid data is refused: {data:?}"
        );
        let saved = edit.save_incremental().expect("unaffected save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        assert_eq!(
            reopened.page_annotation_exdata(0).expect("after refusal"),
            before,
            "the annotation keeps its previous /ExData"
        );
        let annotation = reopened
            .get_object(pdf2::ObjectId::new(4, 0))
            .expect("annotation object")
            .as_dict()
            .cloned()
            .expect("annotation dictionary");
        assert_eq!(
            annotation.get(b"Contents"),
            Some(&pdf2::Object::string("keep"))
        );
    }
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("reopen"));
    assert!(edit.set_page_annotation_exdata(0, 9, None).is_err());
}

#[test]
fn empty_exdata_type_and_subtype_names_are_refused() {
    for exdata in ["<< /Type / >>", "<< /Subtype / >>"] {
        let bytes = with_annotation(exdata, "");
        let document = Document::open(&bytes[..]).expect("opens");
        let error = document
            .page_annotation_exdata(0)
            .expect_err("empty ExData name refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{exdata}: {error:?}"
        );
    }
}
