//! Common annotation `/ca` non-stroking constant opacity (§12.5.2 Table 166).

use pdf2::{AnnotationAlphaDetail, Document, Error, MutableDocument, Object, ObjectId};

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

fn single(annotation: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        annotation.into(),
    ])
}

fn infinite_literal() -> String {
    format!("{}.0", "9".repeat(400))
}

#[test]
fn reads_absent_null_and_valid_alphas_in_annots_order() {
    let bytes = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R << /Type /Annot /Subtype /Text \
         /Rect [0 0 20 20] /ca 0.75 >>] >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /ca 0 >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [10 10 20 20] /ca 1 >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [20 20 30 30] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [30 30 40 40] /ca null >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [40 40 50 50] /ca .25 >>".into(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert_eq!(
        document
            .page_annotation_alpha_details(0)
            .expect("alpha details"),
        vec![
            AnnotationAlphaDetail {
                id: Some(ObjectId::new(4, 0)),
                alpha: 0.0,
            },
            AnnotationAlphaDetail {
                id: Some(ObjectId::new(5, 0)),
                alpha: 1.0,
            },
            AnnotationAlphaDetail {
                id: Some(ObjectId::new(6, 0)),
                alpha: 1.0,
            },
            AnnotationAlphaDetail {
                id: Some(ObjectId::new(7, 0)),
                alpha: 1.0,
            },
            AnnotationAlphaDetail {
                id: Some(ObjectId::new(8, 0)),
                alpha: 0.25,
            },
            AnnotationAlphaDetail {
                id: None,
                alpha: 0.75
            },
        ]
    );
}

#[test]
fn reads_indirect_alpha_value() {
    let bytes = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /ca 5 0 R >>".into(),
        "0.5".into(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert_eq!(
        document
            .page_annotation_alpha_details(0)
            .expect("alpha details"),
        vec![AnnotationAlphaDetail {
            id: Some(ObjectId::new(4, 0)),
            alpha: 0.5,
        }]
    );
}

#[test]
fn refuses_malformed_non_finite_and_out_of_range_alphas() {
    for value in [
        "(half)",
        "/half",
        "[0.25]",
        "<< /ca 0.25 >>",
        "true",
        "-0.1",
        "1.5",
        "2",
    ] {
        let pdf = single(&format!(
            "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /ca {value} >>"
        ));
        let document = Document::open(&pdf[..]).expect("opens");
        let result = document.page_annotation_alpha_details(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "/ca {value}: {result:?}"
        );
    }
    let huge = infinite_literal();
    let pdf = single(&format!(
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /ca {huge} >>"
    ));
    let document = Document::open(&pdf[..]).expect("opens");
    let result = document.page_annotation_alpha_details(0);
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "/ca {huge}: {result:?}"
    );
}

#[test]
fn sets_and_clears_alpha_preserving_ca_and_other_keys() {
    let source = single(
        "<< /Type /Annot /Subtype /Square /Rect [10 10 100 100] \
         /CA 0.75 /Contents (keep) /NM (note-1) >>",
    );
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    edit.set_page_annotation_alpha(0, 0, Some(0.375))
        .expect("set alpha");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_alpha_details(0)
            .expect("alpha details"),
        vec![AnnotationAlphaDetail {
            id: Some(ObjectId::new(4, 0)),
            alpha: 0.375,
        }]
    );
    assert_eq!(
        reopened
            .page_annotation_opacities(0)
            .expect("/CA preserved"),
        vec![0.75]
    );
    let Object::Dictionary(dict) = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object")
    else {
        panic!("annotation object is a dictionary");
    };
    assert!(matches!(dict.get(b"CA"), Some(Object::Real(value)) if *value == 0.75));
    assert!(matches!(dict.get(b"ca"), Some(Object::Real(value)) if *value == 0.375));
    assert!(dict.get(b"Contents").is_some());
    assert!(dict.get(b"NM").is_some());

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    clear
        .set_page_annotation_alpha(0, 0, None)
        .expect("clear alpha");
    let cleared = clear.save_incremental().expect("saves clear");
    let reopened = Document::open(&cleared[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_alpha_details(0)
            .expect("alpha details"),
        vec![AnnotationAlphaDetail {
            id: Some(ObjectId::new(4, 0)),
            alpha: 1.0,
        }]
    );
    assert_eq!(
        reopened
            .page_annotation_opacities(0)
            .expect("/CA preserved"),
        vec![0.75]
    );
    let Object::Dictionary(dict) = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object")
    else {
        panic!("annotation object is a dictionary");
    };
    assert!(dict.get(b"ca").is_none());
    assert!(matches!(dict.get(b"CA"), Some(Object::Real(value)) if *value == 0.75));
    assert!(dict.get(b"Contents").is_some());
    assert!(dict.get(b"NM").is_some());
}

#[test]
fn invalid_alpha_updates_are_refused_before_mutation() {
    let source =
        single("<< /Type /Annot /Subtype /Square /Rect [10 10 100 100] /CA 0.5 /ca 0.25 >>");
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    for alpha in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.1, 1.1] {
        let error = edit
            .set_page_annotation_alpha(0, 0, Some(alpha))
            .expect_err("invalid alpha is refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{alpha}: {error:?}"
        );
    }
    assert!(edit.set_page_annotation_alpha(0, 2, Some(0.5)).is_err());
    let saved = edit.save_incremental().expect("save unchanged");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_alpha_details(0)
            .expect("alpha details"),
        vec![AnnotationAlphaDetail {
            id: Some(ObjectId::new(4, 0)),
            alpha: 0.25,
        }]
    );
    assert_eq!(
        reopened
            .page_annotation_opacities(0)
            .expect("/CA preserved"),
        vec![0.5]
    );
}
