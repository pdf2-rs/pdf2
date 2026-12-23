//! Regression test: a simple font's `/FirstChar` may be an indirect object
//! (7.3.7); the renderer must resolve it so `/Widths` still applies.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number_traced};

fn pdf_with_indirect_first_char() -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.insert(number, out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        &mut out,
    );
    let content = "BT /F1 10 Tf 20 100 Td (AB) Tj ET";
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .as_bytes(),
        &mut out,
    );
    object(
        5,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /FirstChar 6 0 R /LastChar 66 /Widths [500 1000] >>",
        &mut out,
    );
    object(6, b"65", &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 7\n0000000000 65535 f \n");
    for number in 1..7_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn indirect_first_char_keeps_the_widths_table_in_force() {
    // A is 500/1000 em at 10 pt, so B sits 5 pt after A. With /FirstChar
    // unresolved the table is dropped and the built-in glyph advance is used.
    let document = Document::open(pdf_with_indirect_first_char()).expect("open");
    let traced =
        render_page_number_traced(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(traced.glyphs.len(), 2);
    let gap = traced.glyphs[1].x - traced.glyphs[0].x;
    assert!(
        (gap - 5.0).abs() < 0.5,
        "B follows A by the /Widths advance of 5 pt, got {gap}"
    );
}
