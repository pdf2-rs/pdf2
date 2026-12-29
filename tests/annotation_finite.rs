//! Annotation readers refuse non-finite geometry, colours and opacities.
//!
//! A dotted PDF number literal has no finite filter in the lexer, so an
//! oversized literal like `999...9.0` parses to `f64::INFINITY`. Readers must
//! reject it as malformed rather than exposing infinite coordinates or alpha.

use pdf2::{Document, Error};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

fn annotated(annotation: &str) -> Document {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        annotation,
    ]);
    Document::open(&bytes[..]).expect("opens")
}

fn infinite_literal() -> String {
    format!("{}.0", "9".repeat(400))
}

fn assert_malformed<T: core::fmt::Debug>(result: pdf2::Result<T>, what: &str) {
    let error = result.expect_err(what);
    assert!(
        matches!(error, Error::Malformed { .. }),
        "{what}: {error:?}"
    );
}

#[test]
fn line_annotation_rect_refuses_non_finite_coordinate() {
    let huge = infinite_literal();
    let document = annotated(&format!(
        "<< /Type /Annot /Subtype /Line /Rect [0 0 {huge} 10] /L [1 2 3 4] >>"
    ));
    assert_malformed(
        document.page_line_annotations(0),
        "line /Rect infinite coordinate",
    );
}

#[test]
fn redact_annotation_rect_and_fill_colour_refuse_non_finite_values() {
    let huge = infinite_literal();
    let bad_rect = annotated(&format!(
        "<< /Type /Annot /Subtype /Redact /Rect [0 0 {huge} 10] >>"
    ));
    assert_malformed(
        bad_rect.redact_annotations(0),
        "redact /Rect infinite coordinate",
    );
    let bad_colour = annotated(&format!(
        "<< /Type /Annot /Subtype /Redact /Rect [0 0 10 10] /IC [0 {huge} 0] >>"
    ));
    assert_malformed(
        bad_colour.redact_annotations(0),
        "redact /IC infinite component",
    );
}

#[test]
fn annotation_details_refuse_non_finite_quad_points_and_colour() {
    let huge = infinite_literal();
    let bad_quads = annotated(&format!(
        "<< /Type /Annot /Subtype /Highlight /Rect [0 0 10 10] /QuadPoints [{huge} 1 2 3 4 5 6 7] >>"
    ));
    assert_malformed(
        bad_quads.page_annotation_details(0),
        "highlight /QuadPoints infinite coordinate",
    );
    let bad_colour = annotated(&format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /C [1 0 {huge}] >>"
    ));
    assert_malformed(
        bad_colour.page_annotation_details(0),
        "square /C infinite component",
    );
    let bad_interior = annotated(&format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /IC [{huge} 0 0] >>"
    ));
    assert_malformed(
        bad_interior.page_annotation_interior_colours(0),
        "square /IC infinite component",
    );
}

#[test]
fn annotation_opacity_refuses_non_finite_ca() {
    let huge = infinite_literal();
    let document = annotated(&format!(
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /CA {huge} >>"
    ));
    assert_malformed(
        document.page_annotation_opacities(0),
        "annotation /CA infinite opacity",
    );
    assert_malformed(
        document.page_annotation_details(0),
        "annotation detail /CA infinite opacity",
    );
}
