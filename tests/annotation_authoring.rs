//! Library tests for annotation authoring: generated appearances, round trips
//! through an incremental save, colour edits and refusals.

use pdf2::{Dictionary, Document, Error, MutableDocument, Object, ObjectId, Rect};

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

fn blank_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 320] /Resources << >> >>".into(),
    ])
}

fn blank_edit() -> MutableDocument {
    MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf opens"))
}

fn dict_of(document: &Document, id: ObjectId) -> Dictionary {
    document
        .get_object(id)
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation is a dictionary")
}

fn form_stream_of(document: &Document, id: ObjectId) -> Dictionary {
    let dict = dict_of(document, id);
    let ap = dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP dictionary");
    let normal = ap.get(b"N").and_then(Object::as_reference).expect("/AP /N");
    let object = document.get_object(normal).expect("appearance object");
    let stream = object.as_stream().expect("appearance is a stream");
    stream.dict().clone()
}

fn array_numbers(value: &Object) -> Vec<f64> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|item| item.as_real().expect("number"))
        .collect()
}

#[test]
fn authored_annotations_round_trip_with_generated_appearances() {
    let mut edit = blank_edit();
    let expected_rect = |x0, y0, x1, y1| Rect::new(x0, y0, x1, y1);
    let highlight = edit
        .add_highlight_annotation(
            0,
            expected_rect(10.0, 250.0, 80.0, 280.0),
            [1.0, 0.0, 0.0],
            Some("highlight note"),
        )
        .expect("highlight");
    let underline = edit
        .add_underline_annotation(
            0,
            expected_rect(100.0, 250.0, 180.0, 280.0),
            [0.0, 0.0, 1.0],
            None,
        )
        .expect("underline");
    let strikeout = edit
        .add_strikeout_annotation(
            0,
            expected_rect(200.0, 250.0, 280.0, 280.0),
            [0.0, 0.5, 0.0],
            Some("strike note"),
        )
        .expect("strikeout");
    let text = edit
        .add_text_annotation(
            0,
            expected_rect(10.0, 190.0, 50.0, 230.0),
            "sticky note",
            [1.0, 0.8, 0.0],
        )
        .expect("text");
    let free_text = edit
        .add_free_text_annotation(
            0,
            expected_rect(80.0, 190.0, 220.0, 230.0),
            "Hello (PDF) \\ world",
            12.0,
            [0.1, 0.2, 0.3],
        )
        .expect("free text");
    let square = edit
        .add_square_annotation(
            0,
            expected_rect(230.0, 190.0, 290.0, 230.0),
            [0.0, 0.0, 1.0],
            None,
            2.0,
        )
        .expect("square");
    let circle = edit
        .add_circle_annotation(
            0,
            expected_rect(10.0, 120.0, 80.0, 180.0),
            [0.0, 1.0, 0.0],
            Some([1.0, 1.0, 0.0]),
            2.0,
        )
        .expect("circle");
    let line = edit
        .add_line_annotation(0, (100.0, 120.0), (200.0, 160.0), [0.5, 0.0, 0.5], 3.0)
        .expect("line");
    let ids = [
        highlight, underline, strikeout, text, free_text, square, circle, line,
    ];

    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let annotations = reopened.annotations().expect("annotations");
    assert_eq!(annotations.len(), 8);
    let subtypes: Vec<&str> = annotations
        .iter()
        .map(|(_, annotation)| annotation.subtype.as_str())
        .collect();
    assert_eq!(
        subtypes,
        vec![
            "Highlight",
            "Underline",
            "StrikeOut",
            "Text",
            "FreeText",
            "Square",
            "Circle",
            "Line",
        ]
    );
    for (_, annotation) in &annotations {
        assert_eq!(
            annotation.flags, 4,
            "print flag set on every authored annotation"
        );
    }
    assert_eq!(annotations[0].1.contents.as_deref(), Some("highlight note"));
    assert_eq!(annotations[1].1.contents, None);
    assert_eq!(annotations[2].1.contents.as_deref(), Some("strike note"));
    assert_eq!(annotations[3].1.contents.as_deref(), Some("sticky note"));
    assert_eq!(
        annotations[4].1.contents.as_deref(),
        Some("Hello (PDF) \\ world")
    );
    assert_eq!(
        annotations[0].1.rect,
        expected_rect(10.0, 250.0, 80.0, 280.0)
    );

    for (id, (_, annotation)) in ids.iter().zip(&annotations) {
        let dict = dict_of(&reopened, *id);
        assert_eq!(dict.get(b"Type"), Some(&Object::name("Annot")));
        assert_eq!(
            dict.get(b"Subtype"),
            Some(&Object::name(annotation.subtype.as_str()))
        );
        assert_eq!(dict.get(b"F"), Some(&Object::Integer(4)));
        assert!(dict.contains_key(b"C"));
        let stream = form_stream_of(&reopened, *id);
        assert_eq!(stream.get(b"Type"), Some(&Object::name("XObject")));
        assert_eq!(stream.get(b"Subtype"), Some(&Object::name("Form")));
        assert!(stream.contains_key(b"BBox"));
        assert!(stream.contains_key(b"Resources"));
        let bbox = array_numbers(stream.get(b"BBox").expect("/BBox"));
        assert!((bbox[2] - annotation.rect.width()).abs() < 1e-6);
        assert!((bbox[3] - annotation.rect.height()).abs() < 1e-6);
    }

    let highlight = dict_of(&reopened, ids[0]);
    let quad = array_numbers(highlight.get(b"QuadPoints").expect("/QuadPoints"));
    assert_eq!(
        quad,
        vec![10.0, 280.0, 80.0, 280.0, 10.0, 250.0, 80.0, 250.0]
    );
    assert_eq!(
        array_numbers(highlight.get(b"C").expect("/C")),
        vec![1.0, 0.0, 0.0]
    );

    let text = dict_of(&reopened, ids[3]);
    assert_eq!(text.get(b"Name"), Some(&Object::name("Note")));

    let free_text = dict_of(&reopened, ids[4]);
    let da = free_text
        .get(b"DA")
        .and_then(Object::as_string)
        .expect("/DA string")
        .text_value();
    assert!(da.contains("/Helv 12.00 Tf"), "{da}");
    let free_stream = form_stream_of(&reopened, ids[4]);
    let resources = free_stream
        .get(b"Resources")
        .and_then(Object::as_dict)
        .expect("/Resources");
    let fonts = resources
        .get(b"Font")
        .and_then(Object::as_dict)
        .expect("/Font");
    let helvetica = fonts.get(b"Helv").and_then(Object::as_dict).expect("/Helv");
    assert_eq!(helvetica.get(b"BaseFont"), Some(&Object::name("Helvetica")));
    assert_eq!(
        helvetica.get(b"Encoding"),
        Some(&Object::name("WinAnsiEncoding"))
    );

    let square = dict_of(&reopened, ids[5]);
    assert!(square.contains_key(b"Border"));
    assert!(square.contains_key(b"BS"));
    let line = dict_of(&reopened, ids[7]);
    assert_eq!(
        array_numbers(line.get(b"L").expect("/L")),
        vec![100.0, 120.0, 200.0, 160.0]
    );
    assert!(annotations[7].1.rect.x0 <= 100.0 && annotations[7].1.rect.y0 <= 120.0);
    assert!(annotations[7].1.rect.x1 >= 200.0 && annotations[7].1.rect.y1 >= 160.0);
}

#[test]
fn annotation_color_can_be_updated_and_invalid_colors_refused() {
    let mut edit = blank_edit();
    edit.add_highlight_annotation(0, Rect::new(10.0, 10.0, 60.0, 40.0), [1.0, 0.0, 0.0], None)
        .expect("highlight");
    edit.set_page_annotation_color(0, 0, [0.2, 0.3, 0.4])
        .expect("set color");
    assert!(
        edit.set_page_annotation_color(0, 0, [f64::NAN, 0.0, 0.0])
            .is_err()
    );
    assert!(
        edit.set_page_annotation_color(0, 0, [1.5, 0.0, 0.0])
            .is_err()
    );
    assert!(
        edit.set_page_annotation_color(0, 9, [0.0, 0.0, 0.0])
            .is_err()
    );
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let id = reopened.annotations().expect("annotations")[0]
        .1
        .id
        .expect("id");
    let color = array_numbers(dict_of(&reopened, id).get(b"C").expect("/C"));
    assert_eq!(color, vec![0.2, 0.3, 0.4]);
}

#[test]
fn invalid_authoring_inputs_are_refused_without_adding_objects() {
    let mut edit = blank_edit();
    let before = edit.changes().len();
    let rect = Rect::new(10.0, 10.0, 50.0, 40.0);

    let err = edit
        .add_highlight_annotation(0, Rect::new(10.0, 10.0, 10.0, 40.0), [1.0, 0.0, 0.0], None)
        .expect_err("zero-width rect");
    assert!(err.to_string().contains("positive width"));
    assert!(
        edit.add_underline_annotation(
            0,
            Rect {
                x0: f64::NAN,
                y0: 0.0,
                x1: 10.0,
                y1: 10.0,
            },
            [0.0, 0.0, 0.0],
            None,
        )
        .is_err()
    );
    assert!(
        edit.add_strikeout_annotation(0, rect, [f64::INFINITY, 0.0, 0.0], None)
            .is_err()
    );
    assert!(
        edit.add_text_annotation(0, rect, "note", [-0.1, 0.0, 0.0])
            .is_err()
    );
    assert!(
        edit.add_free_text_annotation(0, rect, "text", 0.0, [0.0, 0.0, 0.0])
            .is_err()
    );
    assert!(
        edit.add_free_text_annotation(0, rect, "text", -3.0, [0.0, 0.0, 0.0])
            .is_err()
    );
    assert!(
        edit.add_square_annotation(0, rect, [0.0, 0.0, 0.0], None, 0.0)
            .is_err()
    );
    assert!(
        edit.add_circle_annotation(0, rect, [0.0, 0.0, 0.0], Some([2.0, 0.0, 0.0]), 1.0)
            .is_err()
    );
    assert!(
        edit.add_line_annotation(0, (10.0, 10.0), (10.0, 10.0), [0.0, 0.0, 0.0], 1.0)
            .is_err()
    );
    assert!(
        edit.add_line_annotation(0, (f64::NAN, 10.0), (20.0, 20.0), [0.0, 0.0, 0.0], 1.0,)
            .is_err()
    );
    assert!(
        edit.add_highlight_annotation(7, rect, [0.0, 0.0, 0.0], None)
            .is_err()
    );
    let long = "a".repeat(4097);
    let err = edit
        .add_text_annotation(0, rect, &long, [0.0, 0.0, 0.0])
        .expect_err("oversized contents");
    assert!(matches!(err, Error::TooMany { .. }));
    assert_eq!(edit.changes().len(), before, "refusals add no objects");
}

#[test]
fn adding_past_the_annotation_cap_is_refused() {
    let mut entries = String::new();
    for index in 0..4096 {
        if index > 0 {
            entries.push(' ');
        }
        entries.push_str("4 0 R");
    }
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [{entries}] >>"),
        "<< /Type /Annot /Subtype /Text /Rect [10 10 20 20] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(pdf).expect("pdf opens"));
    let err = edit
        .add_highlight_annotation(0, Rect::new(10.0, 10.0, 20.0, 20.0), [1.0, 0.0, 0.0], None)
        .expect_err("annotation cap");
    assert!(matches!(err, Error::TooMany { .. }));
}

#[test]
fn annotation_setters_refuse_oversized_text_and_non_finite_rects() {
    let mut edit = blank_edit();
    edit.add_highlight_annotation(0, Rect::new(10.0, 10.0, 60.0, 40.0), [1.0, 0.0, 0.0], None)
        .expect("highlight");
    let before = edit.changes().len();
    let next = edit.next_object();
    let long = "x".repeat(4097);
    assert!(matches!(
        edit.set_page_annotation_contents(0, 0, Some(&long)),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        edit.set_page_annotation_subject(0, 0, Some(&long)),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        edit.set_page_annotation_title(0, 0, Some(&long)),
        Err(Error::TooMany { .. })
    ));
    assert!(
        edit.set_page_annotation_rect(
            0,
            0,
            Rect {
                x0: f64::NAN,
                y0: 0.0,
                x1: 10.0,
                y1: 10.0,
            },
        )
        .is_err()
    );
    assert_eq!(edit.changes().len(), before, "refusals change nothing");
    assert_eq!(
        edit.next_object(),
        next,
        "refusals consume no object numbers"
    );
}

#[test]
fn malformed_annots_refuses_a_link_without_adding_an_object() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots 42 >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(pdf).expect("pdf opens"));
    assert!(
        edit.add_uri_link_annotation(0, Rect::new(10.0, 10.0, 20.0, 20.0), "https://x.test/")
            .is_err()
    );
    assert!(edit.changes().is_empty(), "the refusal added no annotation");
    assert!(
        edit.add_link_annotation_with_view(
            0,
            Rect::new(10.0, 10.0, 20.0, 20.0),
            0,
            &pdf2::DestinationView::Fit
        )
        .is_err()
    );
    assert!(edit.changes().is_empty(), "the refusal added no annotation");
}

#[test]
fn free_text_appearance_splits_on_all_line_endings() {
    for (ending, label) in [("\r", "CR"), ("\r\n", "CRLF"), ("\n", "LF")] {
        let mut edit = blank_edit();
        let id = edit
            .add_free_text_annotation(
                0,
                Rect::new(20.0, 20.0, 300.0, 180.0),
                &format!("Line one{ending}Line two"),
                12.0,
                [0.0, 0.0, 0.0],
            )
            .expect("free text");
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        let dict = dict_of(&reopened, id);
        let ap = dict
            .get(b"AP")
            .and_then(Object::as_dict)
            .expect("/AP dictionary");
        let normal = ap.get(b"N").and_then(Object::as_reference).expect("/AP /N");
        let stream = reopened
            .get_object(normal)
            .expect("appearance object")
            .as_stream()
            .cloned()
            .expect("appearance stream");
        let content = String::from_utf8_lossy(stream.data());
        assert!(content.contains("(Line one) Tj"), "{label}: {content:?}");
        assert!(content.contains("(Line two) Tj"), "{label}: {content:?}");
        assert!(!content.contains('\r'), "{label}: {content:?}");
    }
}
