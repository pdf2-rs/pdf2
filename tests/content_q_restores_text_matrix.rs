//! Regression test: `q`/`Q` inside a text object save and restore the text
//! matrix and text line matrix as well as the text state (9.4.1).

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

fn document(content: &str) -> Document {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, &body),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /Encoding /WinAnsiEncoding /FirstChar 65 /LastChar 67 /Widths [500 500 500] >>",
        ),
    ]))
    .expect("document opens")
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn q_restores_the_text_matrix_and_line_position() {
    // A is shown at (100, 100); inside `q` Td moves to (100, 150) and shows B;
    // `Q` restores the text and text line matrices, so C continues after A at
    // (105, 100). A reader that leaves the moved line position in place appends
    // C to B's line and reports "BC\nA".
    let document = document("BT /F1 10 Tf 100 100 Td (A) Tj q 0 50 Td (B) Tj Q (C) Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "B\nAC");
    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].text, "B");
    close(spans[0].bounds.x0, 100.0, "B x0");
    close(spans[0].bounds.x1, 105.0, "B x1");
    close(spans[0].bounds.y0, 150.0, "B y0");
    assert_eq!(spans[1].text, "AC");
    close(spans[1].bounds.x0, 100.0, "AC x0");
    close(spans[1].bounds.x1, 110.0, "AC x1");
    close(spans[1].bounds.y0, 100.0, "AC y0");

    let hit = &document.search_matches("C").expect("matches")[0].matches[0];
    assert_eq!((hit.text.as_str(), hit.start, hit.end), ("C", 1, 2));
    close(hit.bounds.x0, 105.0, "C x0");
    close(hit.bounds.y0, 100.0, "C y0");
}
