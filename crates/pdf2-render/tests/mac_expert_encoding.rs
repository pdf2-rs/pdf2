//! `MacExpertEncoding` (ISO 32000-2 Annex D.4) selects glyphs in rendering,
//! and `/Differences` overrides it.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number_traced};

fn document(encoding: &str, content: &str) -> Document {
    let objects: Vec<(u32, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 160] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (
            4,
            [
                format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
                content.as_bytes(),
                b"\nendstream",
            ]
            .concat(),
        ),
        (
            5,
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
                 /Encoding {encoding} >>"
            )
            .into_bytes(),
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in &objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    Document::open(out).expect("document opens")
}

fn render(encoding: &str, content: &str) -> (Vec<u8>, Vec<String>) {
    let doc = document(encoding, content);
    let traced = render_page_number_traced(&doc, 0, &RenderOptions::default()).expect("render");
    let texts = traced
        .glyphs
        .iter()
        .map(|glyph| glyph.text.clone())
        .collect();
    (traced.page.canvas.pixels().to_vec(), texts)
}

#[test]
fn mac_expert_codes_draw_the_same_glyphs_as_their_characters() {
    // 0x47 is onequarter and 0x2C is comma in MacExpertEncoding; WinAnsi plus
    // /Differences names the same two characters at A and B.
    let (expert, expert_text) = render("/MacExpertEncoding", "BT /F1 24 Tf 20 80 Td (G,) Tj ET");
    let (direct, direct_text) = render(
        "<< /BaseEncoding /WinAnsiEncoding /Differences [65 /onequarter 66 /comma] >>",
        "BT /F1 24 Tf 20 80 Td (AB) Tj ET",
    );
    assert_eq!(expert_text, ["\u{00BC}", ","]);
    assert_eq!(direct_text, ["\u{00BC}", ","]);
    assert_eq!(
        expert, direct,
        "the expert codes selected the same outlines"
    );
}

#[test]
fn mac_expert_differences_override_the_drawn_glyph() {
    // Code 0x2C is comma in the base table; /Differences replaces it with A,
    // so the page matches WinAnsi's A exactly.
    let (overridden, texts) = render(
        "<< /BaseEncoding /MacExpertEncoding /Differences [44 /A] >>",
        "BT /F1 24 Tf 20 80 Td (,) Tj ET",
    );
    let (direct, _) = render("/WinAnsiEncoding", "BT /F1 24 Tf 20 80 Td (A) Tj ET");
    assert_eq!(texts, ["A"]);
    assert_eq!(overridden, direct, "the override drew the A outline");
}
