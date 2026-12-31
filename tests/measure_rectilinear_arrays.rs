//! Rectilinear measure number-format and coordinate arrays (§12.9.1 Tables
//! 267-268): reading, setting, clearing and malformed input.

use pdf2::{
    Dictionary, Document, Error, Measurement, MutableDocument, NumberFormat, Object, ObjectId,
    RectilinearMeasure,
};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Rotate 90 \
         /Measure 8 0 R /Annots [4 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Contents (keep) \
         /Measure 9 0 R >>"
            .into(),
        "<< /Type /NumberFormat /U (ft) /C 0.5 /F /D /D 100 /FD true \
         /RT (,) /RD (.) /PS ( ) /SS ( ) /O /S >>"
            .into(),
        "[5 0 R]".into(),
        "<< /U (m) /C 2 >>".into(),
        "<< /Type /Measure /Subtype /RL /R (1:100) /Foo 42 /X 6 0 R \
         /Y [7 0 R] /D [<< /U (ft) /C 1 >> << /U (in) /C 12 /F /F /D 8 >>] \
         /A [<< /U (sq ft) /C 1 >>] /T [<< /U (deg) /C 1 >>] \
         /S [<< /U (pct) /C 100 >>] /O [10 20] /CYX 2.5 >>"
            .into(),
        "<< /Type /Measure /Subtype /RL /R (annot ratio) /Keep (yes) \
         /X [<< /U (mm) /C 1 >>] /D [<< /U (mm) /C 1 >>] \
         /A [<< /U (sq mm) /C 1 >>] >>"
            .into(),
    ])
}

fn simple_page() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn page_with_measure(measure: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Measure {measure} >>"),
    ])
}

fn full_format(unit: &str, conversion: f64) -> NumberFormat {
    NumberFormat {
        unit: unit.into(),
        conversion,
        fraction: Some("D".into()),
        precision: Some(100),
        fixed: Some(true),
        thousands_separator: Some(",".into()),
        decimal_separator: Some(".".into()),
        prefix: Some(" ".into()),
        suffix: Some(" ".into()),
        label_position: Some("S".into()),
    }
}

fn expected_page_measure() -> RectilinearMeasure {
    RectilinearMeasure {
        x: vec![full_format("ft", 0.5)],
        y: vec![simple_format("m", 2.0)],
        distance: vec![
            simple_format("ft", 1.0),
            NumberFormat {
                fraction: Some("F".into()),
                precision: Some(8),
                ..simple_format("in", 12.0)
            },
        ],
        area: vec![simple_format("sq ft", 1.0)],
        angle: vec![simple_format("deg", 1.0)],
        slope: vec![simple_format("pct", 100.0)],
        origin: Some([10.0, 20.0]),
        cyx: Some(2.5),
    }
}

fn simple_format(unit: &str, conversion: f64) -> NumberFormat {
    NumberFormat {
        unit: unit.into(),
        conversion,
        fraction: None,
        precision: None,
        fixed: None,
        thousands_separator: None,
        decimal_separator: None,
        prefix: None,
        suffix: None,
        label_position: None,
    }
}

fn annotation_dict(document: &Document, number: u32) -> Dictionary {
    document
        .get_object(ObjectId::new(number, 0))
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dictionary")
}

#[test]
fn rectilinear_arrays_read_page_and_annotation_with_indirect_entries() {
    let document = open(&base());
    assert_eq!(
        document
            .page_rectilinear_measure(0)
            .expect("read page measure"),
        Some(expected_page_measure())
    );
    assert_eq!(
        document
            .annotation_rectilinear_measure(0, 0)
            .expect("read annotation measure"),
        Some(RectilinearMeasure {
            x: vec![simple_format("mm", 1.0)],
            distance: vec![simple_format("mm", 1.0)],
            area: vec![simple_format("sq mm", 1.0)],
            ..RectilinearMeasure::default()
        })
    );
    // The existing scale-ratio reader still sees both measures.
    assert_eq!(
        document
            .annotation_measure(0, 0)
            .expect("annotation measurement"),
        Some(Measurement {
            subtype: "RL".into(),
            scale_ratio: Some("annot ratio".into()),
        })
    );
}

#[test]
fn rectilinear_arrays_absent_or_other_subtype_read_none() {
    let missing = open(&simple_page());
    assert_eq!(missing.page_rectilinear_measure(0).expect("absent"), None);
    assert_eq!(
        open(&page_with_measure("<< /Type /Measure /Subtype /GEO >>"))
            .page_rectilinear_measure(0)
            .expect("geo is not rectilinear"),
        None
    );
    assert_eq!(
        open(&page_with_measure("<< /Type /Measure /Subtype /Other >>"))
            .page_rectilinear_measure(0)
            .expect("other subtype"),
        None
    );
    assert_eq!(
        open(&page_with_measure("<< /Type /Something /Subtype /RL >>"))
            .page_rectilinear_measure(0)
            .expect("wrong type"),
        None
    );
    assert_eq!(
        open(&page_with_measure("42"))
            .page_rectilinear_measure(0)
            .expect("non-dictionary measure"),
        None
    );
    // An absent subtype defaults to /RL.
    assert_eq!(
        open(&page_with_measure("<< /R (1:1) >>"))
            .page_rectilinear_measure(0)
            .expect("default RL"),
        Some(RectilinearMeasure::default())
    );
}

#[test]
fn rectilinear_arrays_set_and_clear_preserve_ratio_and_unrelated_keys() {
    let base = base();
    let mut edit = MutableDocument::new(open(&base));
    let replacement = RectilinearMeasure {
        x: vec![simple_format("cm", 0.1)],
        y: vec![simple_format("mm", 1.0)],
        distance: vec![simple_format("cm", 1.0)],
        area: vec![simple_format("sq cm", 1.0)],
        angle: vec![simple_format("rad", 0.5)],
        slope: vec![simple_format("deg", 2.0)],
        origin: Some([-5.0, 7.5]),
        cyx: Some(10.0),
    };
    edit.set_page_rectilinear_measure(0, Some(&replacement))
        .expect("set page arrays");
    edit.set_page_annotation_rectilinear_measure(
        0,
        0,
        Some(&RectilinearMeasure {
            x: vec![simple_format("in", 0.5)],
            distance: vec![simple_format("in", 1.0)],
            area: vec![simple_format("sq in", 1.0)],
            ..RectilinearMeasure::default()
        }),
    )
    .expect("set annotation arrays");
    let saved = edit.save_incremental().expect("save incremental");
    assert!(saved.starts_with(&base));

    let reopened = open(&saved);
    assert_eq!(
        reopened.page_rectilinear_measure(0).expect("read page"),
        Some(replacement)
    );
    assert_eq!(
        reopened
            .annotation_rectilinear_measure(0, 0)
            .expect("read annotation"),
        Some(RectilinearMeasure {
            x: vec![simple_format("in", 0.5)],
            distance: vec![simple_format("in", 1.0)],
            area: vec![simple_format("sq in", 1.0)],
            ..RectilinearMeasure::default()
        })
    );
    assert_eq!(
        reopened.measurements(0).expect("measurements")[0].scale_ratio,
        Some("1:100".into())
    );
    let page = reopened
        .get_object(ObjectId::new(3, 0))
        .expect("page")
        .as_dict()
        .cloned()
        .expect("page dictionary");
    assert_eq!(
        page.get(b"Measure"),
        Some(&Object::Reference(ObjectId::new(8, 0))),
        "an indirect /Measure stays indirect"
    );
    let measure = reopened
        .get_object(ObjectId::new(8, 0))
        .expect("page measure")
        .as_dict()
        .cloned()
        .expect("page measure dictionary");
    assert_eq!(measure.get(b"Foo"), Some(&Object::Integer(42)));
    assert!(measure.contains_key(b"X"));
    assert_eq!(
        annotation_dict(&reopened, 4).get(b"Measure"),
        Some(&Object::Reference(ObjectId::new(9, 0)))
    );
    let annotation_measure = reopened
        .get_object(ObjectId::new(9, 0))
        .expect("annotation measure")
        .as_dict()
        .cloned()
        .expect("annotation measure dictionary");
    assert_eq!(
        annotation_measure
            .get(b"Keep")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("yes".into())
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_rectilinear_measure(0).expect("clear page");
    edit.clear_page_annotation_rectilinear_measure(0, 0)
        .expect("clear annotation");
    let saved = edit.save_incremental().expect("save cleared");
    let reopened = open(&saved);
    assert_eq!(
        reopened
            .page_rectilinear_measure(0)
            .expect("rectilinear shell remains for /R"),
        Some(RectilinearMeasure::default())
    );
    assert_eq!(
        reopened.measurements(0).expect("measurements")[0].scale_ratio,
        Some("1:100".into())
    );
    assert_eq!(
        reopened
            .annotation_measure(0, 0)
            .expect("annot measurement"),
        Some(Measurement {
            subtype: "RL".into(),
            scale_ratio: Some("annot ratio".into()),
        })
    );
    let measure = reopened
        .get_object(ObjectId::new(8, 0))
        .expect("page measure")
        .as_dict()
        .cloned()
        .expect("page measure dictionary");
    assert_eq!(measure.get(b"Foo"), Some(&Object::Integer(42)));
    for key in [b"X".as_slice(), b"Y", b"D", b"A", b"T", b"S", b"O", b"CYX"] {
        assert!(!measure.contains_key(key), "cleared {key:?}");
    }
    assert_eq!(
        annotation_dict(&reopened, 4).get(b"Contents"),
        Some(&{
            let mut s = pdf2::PdfString::literal(Vec::new());
            s.set_text_value("keep");
            Object::String(s)
        })
    );
    let annotation_measure = reopened
        .get_object(ObjectId::new(9, 0))
        .expect("annotation measure")
        .as_dict()
        .cloned()
        .expect("annotation measure dictionary");
    assert_eq!(
        annotation_measure
            .get(b"Keep")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("yes".into())
    );
}

#[test]
fn rectilinear_arrays_set_creates_and_clear_removes_measure() {
    let mut edit = MutableDocument::new(open(&simple_page()));
    edit.set_page_rectilinear_measure(
        0,
        Some(&RectilinearMeasure {
            x: vec![simple_format("ft", 1.0)],
            ..RectilinearMeasure::default()
        }),
    )
    .expect("set fresh page");
    let saved = edit.save_incremental().expect("save set");
    let reopened = open(&saved);
    assert_eq!(
        reopened.page_rectilinear_measure(0).expect("read set"),
        Some(RectilinearMeasure {
            x: vec![simple_format("ft", 1.0)],
            ..RectilinearMeasure::default()
        })
    );
    assert!(
        reopened.annotation_measure(0, usize::MAX).is_err(),
        "annotation access still bounds-checks"
    );

    let mut edit = MutableDocument::new(reopened);
    edit.clear_page_rectilinear_measure(0).expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = open(&saved);
    assert_eq!(
        reopened
            .page_rectilinear_measure(0)
            .expect("cleared measure is absent"),
        None
    );
    let page = reopened
        .get_object(ObjectId::new(3, 0))
        .expect("page")
        .as_dict()
        .cloned()
        .expect("page dictionary");
    assert!(!page.contains_key(b"Measure"));

    let mut no_op = MutableDocument::new(open(&simple_page()));
    no_op
        .clear_page_rectilinear_measure(0)
        .expect("no-op clear");
    no_op
        .clear_page_annotation_rectilinear_measure(0, 0)
        .expect_err("missing annotation still errors");
    assert!(
        no_op.changes().is_empty(),
        "refused or no-op clears leave the overlay empty"
    );
}

#[test]
fn rectilinear_arrays_read_rejects_malformed_entries() {
    let cases = [
        "<< /X << /U (ft) /C 1 >> >>",
        "<< /X [1] >>",
        "<< /X [<< /C 1 >>] >>",
        "<< /X [<< /U (ft) >>] >>",
        "<< /X [<< /U (ft) /C (one) >>] >>",
        "<< /X [<< /U (ft) /C 1 /D 0 >>] >>",
        "<< /X [<< /U (ft) /C 1 /D (8) >>] >>",
        "<< /X [<< /U (ft) /C 1 /FD 1 >>] >>",
        "<< /X [<< /U (ft) /C 1 /F (D) >>] >>",
        "<< /X [<< /U (ft) /C 1 /Type /Other >>] >>",
        "<< /O [1 2 3] >>",
        "<< /O [1 (2)] >>",
        "<< /O 1 >>",
        "<< /CYX (2) >>",
    ];
    for case in cases {
        let document = open(&page_with_measure(case));
        assert!(
            document.page_rectilinear_measure(0).is_err(),
            "expected malformed measure for {case}"
        );
    }

    let overflow = vec!["<< /U (u) /C 1 >>"; 4097].join(" ");
    let document = open(&page_with_measure(&format!("<< /X [{overflow}] >>")));
    assert!(matches!(
        document.page_rectilinear_measure(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn rectilinear_arrays_set_rejects_malformed_values_atomically() {
    let base = base();
    let invalid = [
        RectilinearMeasure {
            x: vec![NumberFormat {
                conversion: f64::NAN,
                ..simple_format("ft", 1.0)
            }],
            ..RectilinearMeasure::default()
        },
        RectilinearMeasure {
            x: vec![NumberFormat {
                precision: Some(0),
                ..simple_format("ft", 1.0)
            }],
            ..RectilinearMeasure::default()
        },
        RectilinearMeasure {
            x: vec![NumberFormat {
                fraction: Some("X".into()),
                ..simple_format("ft", 1.0)
            }],
            ..RectilinearMeasure::default()
        },
        RectilinearMeasure {
            origin: Some([f64::INFINITY, 0.0]),
            ..RectilinearMeasure::default()
        },
        RectilinearMeasure {
            cyx: Some(f64::NAN),
            ..RectilinearMeasure::default()
        },
    ];
    for measure in &invalid {
        let mut edit = MutableDocument::new(open(&base));
        edit.set_page_rectilinear_measure(0, Some(measure))
            .expect_err("invalid page arrays");
        edit.set_page_annotation_rectilinear_measure(0, 0, Some(measure))
            .expect_err("invalid annotation arrays");
        assert!(
            edit.changes().is_empty(),
            "refused values leave the overlay untouched"
        );
    }

    let non_annotation = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        "<< /Type /Catalog /Subtype /Square /Rect [0 0 5 5] >>".into(),
    ]);
    let mut edit = MutableDocument::new(open(&non_annotation));
    edit.set_page_annotation_rectilinear_measure(0, 0, Some(&RectilinearMeasure::default()))
        .expect_err("target must be an annotation");
    assert!(edit.changes().is_empty());
}
