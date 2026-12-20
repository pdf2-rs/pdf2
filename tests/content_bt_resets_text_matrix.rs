//! Regression test: `BT` starts a new text object with an identity text matrix.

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

#[test]
fn a_new_text_object_resets_the_text_matrix() {
    // The first text object leaves the text matrix translated to (100, 700).
    // The second `BT` must reset it to the identity before `10 50 Td`, so the
    // second line's box starts at (10, 50), not at the first line's offset.
    let content = "BT /F1 12 Tf 1 0 0 1 100 700 Tm (first) Tj ET\n\
         BT /F1 12 Tf 10 50 Td (second) Tj ET";
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 800] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, &body),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
    ]))
    .expect("document opens");
    let page = document.page(0).expect("page");
    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[1].text, "second");
    assert!(
        (spans[1].bounds.x0 - 10.0).abs() < 0.01 && (spans[1].bounds.y0 - 50.0).abs() < 0.01,
        "the second text object starts at (10, 50), got ({}, {})",
        spans[1].bounds.x0,
        spans[1].bounds.y0
    );
}
