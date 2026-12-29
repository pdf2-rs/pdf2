//! Watermark annotation reading and authoring (§12.5.6.22, Tables 190–191).

use pdf2::{
    Document, Error, MutableDocument, Object, ObjectId, Rect, WatermarkAnnotation,
    WatermarkProperties,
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

fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

fn blank_pdf() -> Vec<u8> {
    let content = stream("0 1 0 rg 0 0 300 300 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R >>",
        &content,
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn infinite_literal() -> String {
    format!("{}.0", "9".repeat(400))
}

fn annotated(annotation: &str) -> Document {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        annotation,
    ]);
    Document::open(&bytes[..]).expect("opens")
}

#[test]
fn watermark_annotations_read_fixed_print_defaults_and_appearance() {
    let appearance = stream("0 0 1 rg 0 0 100 60 re f\n");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [10 20 110 80] /Contents (CONFIDENTIAL) \
         /FixedPrint << /Matrix [0 1 -1 0 12.5 24] /H 5 /V -3 >> /AP << /N 8 0 R >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [0 0 50 50] >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 100 100] /AP << /N 8 0 R >> >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [20 30 80 90] /FixedPrint << /H 7 >> >>",
        &appearance,
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let watermarks = document.watermark_annotations(0).expect("watermarks read");
    assert_eq!(
        watermarks,
        vec![
            WatermarkAnnotation {
                id: Some(ObjectId::new(4, 0)),
                rect: Rect::new(10.0, 20.0, 110.0, 80.0),
                matrix: [0.0, 1.0, -1.0, 0.0, 12.5, 24.0],
                horizontal: 5.0,
                vertical: -3.0,
                has_appearance: true,
            },
            WatermarkAnnotation {
                id: Some(ObjectId::new(6, 0)),
                rect: Rect::new(0.0, 0.0, 100.0, 100.0),
                matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                horizontal: 0.0,
                vertical: 0.0,
                has_appearance: true,
            },
            WatermarkAnnotation {
                id: Some(ObjectId::new(7, 0)),
                rect: Rect::new(20.0, 30.0, 80.0, 90.0),
                matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                horizontal: 7.0,
                vertical: 0.0,
                has_appearance: false,
            },
        ]
    );
    assert!(document.watermark_annotations(9).is_err());
}

#[test]
fn watermark_fixed_print_refuses_malformed_and_non_finite_entries() {
    for annotation in [
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint [1 0 0 1 0 0] >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /Matrix [1 0 0 1 0] >> >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /Matrix [1 0 0 1 0 0 0] >> >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /Matrix [1 0 0 1 0 (x)] >> >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /H (five) >> >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /V true >> >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /AP [1 2] >>",
    ] {
        let document = annotated(annotation);
        let result = document.watermark_annotations(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{annotation}: {result:?}"
        );
    }
    let huge = infinite_literal();
    for annotation in [
        format!(
            "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /Matrix [1 0 0 1 0 {huge}] >> >>"
        ),
        format!(
            "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /H {huge} >> >>"
        ),
        format!(
            "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] /FixedPrint << /V {huge} >> >>"
        ),
    ] {
        let document = annotated(&annotation);
        let result = document.watermark_annotations(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{annotation}: {result:?}"
        );
    }
}

#[test]
fn watermark_authoring_round_trips_fixed_print_and_generated_appearance() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("opens"));
    let properties = WatermarkProperties {
        matrix: [0.0, 1.0, -1.0, 0.0, 12.0, -4.0],
        horizontal: 7.5,
        vertical: -2.5,
        opacity: 0.4,
    };
    let id = edit
        .add_watermark_annotation(
            0,
            Rect::new(20.0, 30.0, 220.0, 130.0),
            "CONFIDENTIAL",
            [0.9, 0.1, 0.1],
            &properties,
        )
        .expect("adds watermark");
    let document = reopened(edit);
    let annotations = document
        .annotations_on(&document.page(0).expect("page"))
        .expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].subtype, "Watermark");
    assert_eq!(annotations[0].contents.as_deref(), Some("CONFIDENTIAL"));
    let watermarks = document.watermark_annotations(0).expect("reads");
    assert_eq!(
        watermarks,
        vec![WatermarkAnnotation {
            id: Some(id),
            rect: Rect::new(20.0, 30.0, 220.0, 130.0),
            matrix: properties.matrix,
            horizontal: 7.5,
            vertical: -2.5,
            has_appearance: true,
        }]
    );
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("watermark dictionary");
    };
    let Object::Dictionary(fixed) = dict.get(b"FixedPrint").expect("fixed print") else {
        panic!("fixed print dictionary");
    };
    let matrix: Vec<f64> = fixed
        .get(b"Matrix")
        .and_then(Object::as_array)
        .expect("matrix")
        .iter()
        .map(|value| value.as_real().expect("number"))
        .collect();
    assert_eq!(matrix, properties.matrix);
    assert_eq!(fixed.get(b"H").and_then(Object::as_real), Some(7.5));
    assert_eq!(fixed.get(b"V").and_then(Object::as_real), Some(-2.5));
    assert_eq!(dict.get(b"CA").and_then(Object::as_real), Some(0.4));
    let Object::Dictionary(ap) = dict.get(b"AP").expect("appearance") else {
        panic!("appearance dictionary");
    };
    assert!(matches!(ap.get(b"N"), Some(Object::Reference(_))));
    let appearance = document
        .page_annotation_appearance(0, 0)
        .expect("appearance read")
        .expect("generated appearance");
    assert!(appearance.bbox.is_some());
    assert!(
        String::from_utf8_lossy(&appearance.data).contains("CONFIDENTIAL"),
        "generated appearance draws the watermark text"
    );
}

#[test]
fn watermark_authoring_refuses_bad_input_atomically() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("opens"));
    let rect = Rect::new(20.0, 30.0, 220.0, 130.0);
    let defaults = WatermarkProperties::default();
    assert!(
        edit.add_watermark_annotation(
            0,
            Rect::new(20.0, 30.0, 20.0, 130.0),
            "DRAFT",
            [0.0; 3],
            &defaults
        )
        .is_err()
    );
    assert!(
        edit.add_watermark_annotation(
            0,
            Rect::new(20.0, 30.0, f64::NAN, 130.0),
            "DRAFT",
            [0.0; 3],
            &defaults
        )
        .is_err()
    );
    assert!(
        edit.add_watermark_annotation(0, rect, "", [0.0; 3], &defaults)
            .is_err()
    );
    assert!(
        edit.add_watermark_annotation(0, rect, "DRAFT\nCOPY", [0.0; 3], &defaults)
            .is_err()
    );
    assert!(
        edit.add_watermark_annotation(0, rect, &"x".repeat(5000), [0.0; 3], &defaults)
            .is_err()
    );
    assert!(
        edit.add_watermark_annotation(0, rect, "DRAFT", [2.0, 0.0, 0.0], &defaults)
            .is_err()
    );
    let mut bad = defaults.clone();
    bad.matrix[3] = f64::NAN;
    assert!(
        edit.add_watermark_annotation(0, rect, "DRAFT", [0.0; 3], &bad)
            .is_err()
    );
    let mut bad = defaults.clone();
    bad.matrix[0] = f64::INFINITY;
    assert!(
        edit.add_watermark_annotation(0, rect, "DRAFT", [0.0; 3], &bad)
            .is_err()
    );
    let mut bad = defaults.clone();
    bad.horizontal = f64::NAN;
    assert!(
        edit.add_watermark_annotation(0, rect, "DRAFT", [0.0; 3], &bad)
            .is_err()
    );
    let mut bad = defaults.clone();
    bad.vertical = f64::INFINITY;
    assert!(
        edit.add_watermark_annotation(0, rect, "DRAFT", [0.0; 3], &bad)
            .is_err()
    );
    for opacity in [f64::NAN, -0.1, 1.1] {
        let mut bad = defaults.clone();
        bad.opacity = opacity;
        assert!(
            edit.add_watermark_annotation(0, rect, "DRAFT", [0.0; 3], &bad)
                .is_err()
        );
    }
    assert!(
        edit.add_watermark_annotation(9, rect, "DRAFT", [0.0; 3], &defaults)
            .is_err()
    );
    assert!(edit.changes().is_empty(), "refusals left no changes");
    let document = reopened(edit);
    assert!(document.watermark_annotations(0).expect("reads").is_empty());
}

#[test]
fn shared_annotation_dictionary_is_not_amplified() {
    let mut shared = String::from(
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] \
         /FixedPrint << /H 1 /V 2 >> /AP << >>",
    );
    for index in 0..16 {
        shared.push_str(&format!(" /Extra{index} ({})", "x".repeat(2048)));
    }
    shared.push_str(" >>");
    let refs = "4 0 R ".repeat(4096);
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{refs}] >>");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &page,
        &shared,
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let watermarks = document.watermark_annotations(0).expect("watermarks read");
    assert_eq!(watermarks.len(), 4096);
    assert!(watermarks.iter().all(|annotation| {
        annotation.id == Some(ObjectId::new(4, 0))
            && annotation.horizontal == 1.0
            && annotation.vertical == 2.0
    }));
    let actions = document
        .page_annotation_additional_actions(0)
        .expect("actions read");
    assert_eq!(actions.len(), 4096);
    assert!(actions.iter().all(Option::is_none));
}

#[test]
fn oversized_annotation_subtype_is_refused() {
    let name = "x".repeat(4097);
    let document = annotated(&format!(
        "<< /Type /Annot /Subtype /{name} /Rect [0 0 10 10] >>"
    ));
    match document.watermark_annotations(0) {
        Err(Error::TooMany {
            what: "a name-key string",
            limit: 4096,
        }) => {}
        other => panic!("unexpected result: {other:?}"),
    }
}
