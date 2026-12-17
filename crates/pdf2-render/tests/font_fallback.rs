//! Non-embedded fonts beyond the literal standard-14 spellings.
//!
//! Real documents name their non-embedded faces with platform aliases such as
//! `/ArialMT`, `/Arial-BoldMT`, `/TimesNewRomanPSMT` and `/CourierNewPSMT`.
//! They must resolve to the bundled metric-compatible outlines rather than the
//! 5×7 bitmap fallback, and an indirect `/BaseFont` name must resolve too.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

/// A one-page PDF painting `Hello` in one non-embedded Type 1 font.
fn pdf_with_base_font(base_font: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 280 90] /Contents 4 0 R \
           /Resources << /Font << /F1 5 0 R >> >> >>",
        &mut out,
    );
    let content = b"BT /F1 36 Tf 18 28 Td (Hello world 123) Tj ET";
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            String::from_utf8_lossy(content)
        )
        .as_bytes(),
        &mut out,
    );
    let font = format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont {base_font} /Encoding /WinAnsiEncoding \
           /FirstChar 32 /LastChar 126 /Widths [{}] >>",
        vec!["500"; 95].join(" ")
    );
    object(5, font.as_bytes(), &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for number in 1..6 {
        let offset = offsets
            .iter()
            .find(|(n, _)| *n == number)
            .map(|(_, o)| *o)
            .unwrap_or(0);
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn render(base_font: &str) -> RenderedPage {
    let document = Document::open(pdf_with_base_font(base_font)).expect("open fixture");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn same_pixels(left: &RenderedPage, right: &RenderedPage) -> bool {
    if left.canvas.width() != right.canvas.width() || left.canvas.height() != right.canvas.height()
    {
        return false;
    }
    for y in 0..left.canvas.height() {
        for x in 0..left.canvas.width() {
            if left.canvas.pixel(x, y) != right.canvas.pixel(x, y) {
                return false;
            }
        }
    }
    true
}

#[test]
fn platform_font_names_use_the_bundled_metric_faces() {
    for (alias, standard) in [
        ("/ArialMT", "/Helvetica"),
        ("/Arial-BoldMT", "/Helvetica-Bold"),
        ("/Arial-ItalicMT", "/Helvetica-Oblique"),
        ("/Arial-BoldItalicMT", "/Helvetica-BoldItalic"),
        ("/TimesNewRomanPSMT", "/Times-Roman"),
        ("/TimesNewRomanPS-BoldMT", "/Times-Bold"),
        ("/CourierNewPSMT", "/Courier"),
        ("/CourierNewPS-BoldMT", "/Courier-Bold"),
    ] {
        let alias_render = render(alias);
        let standard_render = render(standard);
        assert!(
            alias_render.report.to_string() == "all operators supported",
            "{alias}: {}",
            alias_render.report
        );
        assert!(
            same_pixels(&alias_render, &standard_render),
            "{alias} must draw the same outlines as {standard}"
        );
    }
}

#[test]
fn an_indirect_base_font_name_is_resolved() {
    // `/BaseFont 6 0 R`, where object 6 is the name `/ArialMT`: the same page as
    // the direct spelling must draw.
    let direct = render("/ArialMT");
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 280 90] /Contents 4 0 R \
           /Resources << /Font << /F1 5 0 R >> >> >>",
        &mut out,
    );
    let content = b"BT /F1 36 Tf 18 28 Td (Hello world 123) Tj ET";
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            String::from_utf8_lossy(content)
        )
        .as_bytes(),
        &mut out,
    );
    let font = format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont 6 0 R /Encoding /WinAnsiEncoding \
           /FirstChar 32 /LastChar 126 /Widths [{}] >>",
        vec!["500"; 95].join(" ")
    );
    object(5, font.as_bytes(), &mut out);
    object(6, b"/ArialMT", &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 7\n0000000000 65535 f \n");
    for number in 1..7 {
        let offset = offsets
            .iter()
            .find(|(n, _)| *n == number)
            .map(|(_, o)| *o)
            .unwrap_or(0);
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    let document = Document::open(out).expect("open indirect fixture");
    let indirect = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        indirect.report.to_string() == "all operators supported",
        "{}",
        indirect.report
    );
    assert!(same_pixels(&indirect, &direct), "indirect BaseFont draws");
}
