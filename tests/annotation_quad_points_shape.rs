//! `/QuadPoints` is an array of numbers (Table 170); a non-number entry must be
//! refused instead of being skipped and shifting the coordinate pairing.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn annotated(quad_points: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        format!(
            "<< /Type /Annot /Subtype /Highlight /Rect [0 0 10 10] /QuadPoints [{quad_points}] >>"
        ),
    ]))
    .expect("opens")
}

#[test]
fn a_non_number_quad_points_entry_is_refused() {
    let document = annotated("1 2 3 4 5 6 (bad) 7 8");
    let error = document
        .page_annotation_details(0)
        .expect_err("a non-number coordinate cannot be skipped");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn numeric_quad_points_still_pair() {
    let document = annotated("1 2 3 4 5 6 7 8");
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(
        details[0].quad_points,
        vec![(1.0, 2.0), (3.0, 4.0), (5.0, 6.0), (7.0, 8.0)]
    );
}
