//! Annotation `/BE` border effect reading and authoring (§12.5.4 Table 167).

use pdf2::{AnnotationBorderEffect, Document, MutableDocument};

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

fn one_page(annotation: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
        annotation,
        "<< /Type /Annot /Subtype /Square /Rect [20 20 60 60] /BE null >>",
        "<< /Type /Annot /Subtype /Square /Rect [70 20 110 60] /BE << /S /C /I 2 >> >>",
    ])
}

#[test]
fn reads_absent_null_and_both_styles_with_intensity_edges() {
    let bytes =
        one_page("<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BE << /S /C /I 0 >> >>");
    let document = Document::open(bytes).expect("opens");
    let effects = document
        .page_annotation_border_effects(0)
        .expect("reads effects");
    assert_eq!(
        effects,
        vec![
            Some(AnnotationBorderEffect {
                style: "C".into(),
                intensity: 0.0,
            }),
            None,
            Some(AnnotationBorderEffect {
                style: "C".into(),
                intensity: 2.0,
            }),
        ]
    );

    let defaults = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] >>",
        "<< /Type /Annot /Subtype /Square /Rect [20 10 70 60] /BE << /I 2 >> >>",
    ]))
    .expect("opens");
    assert_eq!(
        defaults.page_annotation_border_effects(0).expect("reads"),
        vec![
            None,
            Some(AnnotationBorderEffect {
                style: "S".into(),
                intensity: 2.0,
            }),
        ]
    );
}

#[test]
fn malformed_border_effects_are_refused() {
    for (name, annotation) in [
        (
            "non-dictionary",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BE 7 >>",
        ),
        (
            "unknown style",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BE << /S /D >> >>",
        ),
        (
            "style type",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BE << /S 1 >> >>",
        ),
        (
            "intensity negative",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BE << /S /C /I -0.1 >> >>",
        ),
        (
            "intensity above two",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BE << /S /C /I 2.1 >> >>",
        ),
        (
            "intensity type",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BE << /S /C /I /C >> >>",
        ),
    ] {
        let bytes = pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            annotation,
        ]);
        let document = Document::open(bytes).expect("opens");
        assert!(
            document.page_annotation_border_effects(0).is_err(),
            "{name} must be refused"
        );
    }
}

#[test]
fn write_clear_round_trip_preserves_unrelated_keys_and_refuses_invalid() {
    let bytes = one_page(
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /C [0.2 0.4 0.6] /Contents (keep) /BS << /W 2 /S /D >> >>",
    );
    let document = Document::open(bytes.clone()).expect("opens");
    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_border_effect(
        0,
        0,
        &AnnotationBorderEffect {
            style: "C".into(),
            intensity: 1.5,
        },
    )
    .expect("sets effect");
    edit.set_page_annotation_border_effect(
        0,
        1,
        &AnnotationBorderEffect {
            style: "S".into(),
            intensity: 0.0,
        },
    )
    .expect("sets default effect");
    edit.set_page_annotation_border_effect(
        0,
        2,
        &AnnotationBorderEffect {
            style: "S".into(),
            intensity: 1.0,
        },
    )
    .expect("sets non-zero S effect");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(saved.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_border_effects(0).expect("reads"),
        vec![
            Some(AnnotationBorderEffect {
                style: "C".into(),
                intensity: 1.5,
            }),
            Some(AnnotationBorderEffect {
                style: "S".into(),
                intensity: 0.0,
            }),
            Some(AnnotationBorderEffect {
                style: "S".into(),
                intensity: 1.0,
            }),
        ]
    );
    let text = String::from_utf8_lossy(&saved);
    assert!(text.contains("/C [0.2 0.4 0.6]"));
    assert!(text.contains("(keep)"));
    assert!(text.contains("/BS << /W 2 /S /D >>"));
    assert!(
        text.contains("/BE << /S /S >>"),
        "the default effect omits /I: {text}"
    );

    let mut edit = MutableDocument::new(doc);
    let before = edit.save_incremental().expect("saves");
    let bad_style = AnnotationBorderEffect {
        style: "D".into(),
        intensity: 0.0,
    };
    assert!(
        edit.set_page_annotation_border_effect(0, 0, &bad_style)
            .is_err()
    );
    for intensity in [-0.1, 2.1, f64::NAN, f64::INFINITY] {
        let bad = AnnotationBorderEffect {
            style: "C".into(),
            intensity,
        };
        assert!(edit.set_page_annotation_border_effect(0, 0, &bad).is_err());
    }
    assert!(
        edit.set_page_annotation_border_effect(0, 9, &bad_style)
            .is_err()
    );
    assert!(
        edit.set_page_annotation_border_effect(7, 0, &bad_style)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);

    edit.clear_page_annotation_border_effect(0, 0)
        .expect("clears effect");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        cleared.page_annotation_border_effects(0).expect("reads"),
        vec![
            None,
            Some(AnnotationBorderEffect {
                style: "S".into(),
                intensity: 0.0,
            }),
            Some(AnnotationBorderEffect {
                style: "S".into(),
                intensity: 1.0,
            }),
        ]
    );
    let saved_cleared = edit.save_incremental().expect("saves");
    let text = String::from_utf8_lossy(&saved_cleared);
    assert!(text.contains("/C [0.2 0.4 0.6]"));
    assert!(text.contains("(keep)"));
    assert!(text.contains("/BS << /W 2 /S /D >>"));

    let mut edit2 = MutableDocument::new(
        Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            "7",
        ]))
        .expect("opens"),
    );
    assert!(edit2.clear_page_annotation_border_effect(0, 0).is_err());
    assert!(edit2.clear_page_annotation_border_effect(3, 0).is_err());
}
