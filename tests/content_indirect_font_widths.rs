//! Regression test: a simple font's `/FirstChar` and `/MissingWidth` may be
//! indirect objects (7.3.7); extraction must resolve them like any other entry.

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

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn indirect_first_char_and_missing_width_shape_extracted_advances() {
    // FirstChar is the indirect object 7 (65), /Widths covers A (500) and
    // B (1000), and the descriptor's /MissingWidth is indirect object 8 (250),
    // which supplies the space (code 32). At 10 pt, "A B" advances
    // 5 + 2.5 + 10 = 17.5.
    let content = "BT /F1 10 Tf 100 100 Td (A B) Tj ET";
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = Document::open(pdf(&[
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
             /Encoding /WinAnsiEncoding /FirstChar 7 0 R /LastChar 66 \
             /Widths [500 1000] /FontDescriptor 6 0 R >>",
        ),
        (
            6,
            "<< /Type /FontDescriptor /FontName /X /Flags 32 /MissingWidth 8 0 R >>",
        ),
        (7, "65"),
        (8, "250"),
    ]))
    .expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A B");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 117.5, "span x1");

    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 107.5, "match x0");
    close(hit.bounds.width(), 10.0, "match width");
}

#[test]
fn indirect_type3_subtype_and_matrix_shape_advances() {
    // A Type3 font's /Subtype and the first /FontMatrix entry may be indirect
    // (7.3.7). FontMatrix [0.002 ...] scales /Widths by 2, so a 500-unit width
    // at 10 pt advances 10 units, not 5.
    let content = "BT /F1 10 Tf 100 100 Td (A) Tj ET";
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = Document::open(pdf(&[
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
            "<< /Type /Font /Subtype 6 0 R /BaseFont /X /Encoding /WinAnsiEncoding \
             /FirstChar 65 /LastChar 65 /Widths [500] /FontMatrix [7 0 R 0 0 0 0] >>",
        ),
        (6, "/Type3"),
        (7, "0.002"),
    ]))
    .expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 110.0, "span x1");
}
