//! Consecutive `cm` operators compose in PDF order for extracted text geometry.
//!
//! `8.4.4`: a `cm` matrix is applied before the CTM already in effect, so a
//! later translation is scaled by an earlier scale. The renderer's walker
//! composes `cm` the same way; text spans and search rectangles must agree.

use pdf2::Document;

fn pdf(objects: &[(u32, &str)]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn document_with(content: &str) -> Document {
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, &stream),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
    ]))
    .expect("document opens")
}

#[test]
fn consecutive_cm_operators_apply_the_new_matrix_before_the_current_ctm() {
    // New translate first, then the existing scale: (0, 0) → (10, 0) → (20, 0),
    // and the 10-point em is doubled by the scale.
    let document =
        document_with("q 2 0 0 2 0 0 cm 1 0 0 1 10 0 cm BT /F1 10 Tf 0 0 Td (A) Tj ET Q");
    let page = document.page(0).expect("page");
    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 1);
    let bounds = spans[0].bounds;
    assert!(
        (bounds.x0 - 20.0).abs() < 0.01
            && (bounds.y0 - 0.0).abs() < 0.01
            && (bounds.width() - 10.0).abs() < 0.01
            && (bounds.height() - 20.0).abs() < 0.01,
        "the span is placed by translate-then-scale at (20, 0), got {bounds:?}"
    );
    let matches = document.search_matches("A").expect("matches");
    assert_eq!(matches[0].matches[0].bounds, bounds);
}
