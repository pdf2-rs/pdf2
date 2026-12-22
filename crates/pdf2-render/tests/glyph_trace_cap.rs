//! The traced glyph list is bounded, so a crafted text run cannot grow the
//! render's output allocation without limit (or make the wasm `glyphs()`
//! accessors copy an unbounded array).

use pdf2::Document;
use pdf2_render::{Error, RenderOptions, render_page_number, render_page_number_traced};

fn pdf(text: &str) -> Vec<u8> {
    let content = format!("BT /F1 12 Tf 3 Tr 10 50 Td ({text}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
    ];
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

#[test]
fn a_traced_page_refuses_more_glyphs_than_the_cap_and_keeps_the_cap_exact() {
    let exact = "A".repeat(65_536);
    let document = Document::open(pdf(&exact)).expect("open");
    let traced = render_page_number_traced(&document, 0, &RenderOptions::default())
        .expect("the cap itself is allowed");
    assert_eq!(traced.glyphs.len(), 65_536, "the cap is inclusive");

    let over = "A".repeat(65_537);
    let document = Document::open(pdf(&over)).expect("open");
    let error = render_page_number_traced(&document, 0, &RenderOptions::default())
        .expect_err("one glyph past the cap is refused");
    assert!(
        matches!(error, Error::TooMany { what, limit } if what.contains("traced glyphs") && limit == 65_536),
        "traced glyph cap: {error:?}"
    );
    // The untraced path keeps no glyph list and still renders the same page.
    let plain = render_page_number(&document, 0, &RenderOptions::default())
        .expect("untraced render is unaffected");
    assert_eq!(plain.canvas.width(), 100);
}
