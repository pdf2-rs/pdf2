//! Extracted line order follows the page, not the text space before a `cm`.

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

fn extract(content: &str) -> String {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, &body),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
    ]))
    .expect("document opens");
    let page = document.page(0).expect("page");
    document.extract_text(&page).expect("text")
}

#[test]
fn a_flipped_ctm_reads_the_line_painted_at_the_top_first() {
    // `1 0 0 -1 0 800 cm` flips y: text y=100 lands at page y=700 (top) and
    // y=200 at page y=600 (bottom), so the page reads "top" then "bottom".
    assert_eq!(
        extract(
            "q 1 0 0 -1 0 800 cm BT /F1 12 Tf \
             1 0 0 1 10 100 Tm (top) Tj \
             1 0 0 1 10 200 Tm (bottom) Tj ET Q"
        ),
        "top\nbottom"
    );
}

#[test]
fn a_rotated_ctm_orders_lines_by_where_they_are_painted() {
    // `0 1 -1 0 150 50 cm` maps text (x, y) to page (150 - y, x + 50). The
    // first Tm lands at page (200, 150), the second at page (100, 70): the
    // first is higher on the page even though its text-space y is lower.
    assert_eq!(
        extract(
            "q 0 1 -1 0 150 50 cm BT /F1 12 Tf \
             1 0 0 1 100 -50 Tm (top) Tj \
             1 0 0 1 20 50 Tm (bottom) Tj ET Q"
        ),
        "top\nbottom"
    );
}
