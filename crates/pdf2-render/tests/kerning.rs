//! `TJ`/`Tj` kerning between glyphs (`/K`, 9.2.4): a font's kern pair tightens
//! or loosens the space between two adjacent glyphs, beyond each element's own
//! advance and the array's own numeric adjustments.
//!
//! The fixture is a simple font drawn with the built-in alphabet, carrying a
//! `/Widths` array and a `/K` kern pair. The proof is the traced glyph boxes:
//! with a kern pair the second glyph's baseline origin shifts by the kern, and
//! without one it does not.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number_traced};

/// A one-page PDF: a simple font `F1` at 100 pt drawing `text`, with the given
/// `/Widths` (one width per code, in 1/1000 em) and an optional `/K` kern array.
/// The page is 200×200 with the text at the origin.
fn pdf_with_kern(widths: &[i64], kern: Option<&[i64]>, text: &str) -> Vec<u8> {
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
    // The content stream: select F1 at 100 pt, move to (20, 100), show the text.
    let content = format!("BT /F1 100 Tf 20 100 Td ({text}) Tj ET");
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .as_bytes(),
        &mut out,
    );
    // The font: a simple TrueType-subtype font with FirstChar/Widths and /K.
    // The builtin alphabet draws the letters, so no program is embedded.
    let widths_array: Vec<String> = widths.iter().map(|w| w.to_string()).collect();
    let mut font = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /FirstChar 65 /LastChar {} /Widths [{}]",
        65 + widths.len() as i64 - 1,
        widths_array.join(" ")
    );
    if let Some(kern) = kern {
        let kern_array: Vec<String> = kern.iter().map(|k| k.to_string()).collect();
        font.push_str(&format!(" /K [{}]", kern_array.join(" ")));
    }
    font.push_str(" >>");
    object(5, font.as_bytes(), &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for number in 1..6_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn traced(pdf: Vec<u8>) -> pdf2_render::TracedPage {
    let document = Document::open(pdf).expect("open");
    render_page_number_traced(&document, 0, &RenderOptions::default()).expect("render")
}

#[test]
fn a_kern_pair_shifts_the_second_glyph() {
    // "AB" at 100 pt, each glyph 600 units wide (codes 65 = 'A', 66 = 'B').
    // Without a kern the second glyph sits one advance (600/1000 × 100 = 60 pt)
    // after the first.
    let without = traced(pdf_with_kern(&[600, 600], None, "AB"));
    let first = &without.glyphs[0];
    let second = &without.glyphs[1];
    let gap = second.x - first.x;
    assert!(
        (gap - 60.0).abs() < 0.5,
        "without a kern the glyphs are one advance apart: {gap}"
    );

    // With `/K [65 66 -100]` the pair (A, B) kerns by -100/1000 em, pulling the
    // second glyph 10 pt closer: 60 - 10 = 50 pt.
    let with = traced(pdf_with_kern(&[600, 600], Some(&[65, 66, -100]), "AB"));
    let first = &with.glyphs[0];
    let second = &with.glyphs[1];
    let kerned_gap = second.x - first.x;
    assert!(
        (kerned_gap - 50.0).abs() < 0.5,
        "a -100 kern pulls the pair 10 pt closer: {kerned_gap}"
    );
    assert!(
        (kerned_gap - gap).abs() > 5.0,
        "the kern visibly moved the second glyph: {kerned_gap} vs {gap}"
    );
}

#[test]
fn a_kern_pair_for_other_codes_leaves_the_pair_alone() {
    // A kern for (A, C) must not touch (A, B): the pair is keyed on both codes.
    let rendered = traced(pdf_with_kern(&[600, 600, 600], Some(&[65, 67, -200]), "AB"));
    let gap = rendered.glyphs[1].x - rendered.glyphs[0].x;
    assert!(
        (gap - 60.0).abs() < 0.5,
        "a kern for other codes does not shift (A, B): {gap}"
    );
}
