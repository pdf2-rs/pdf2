//! Font dictionary entries that are indirect objects (7.3.9).
//!
//! The renderer dispatched Type 0 and Type 3 fonts on a direct `/Subtype`, read
//! Type 3 `/FontMatrix` numbers directly, and read a CID descendant's
//! `/Subtype` and `/WMode` directly. These pages make each omission visible in
//! painted pixels or in the traced pen advance.

use pdf2::Document;
use pdf2_render::{
    RenderOptions, RenderedPage, TracedPage, render_page_number, render_page_number_traced,
};

mod common;
use common::FONT_PROGRAM;

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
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

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn traced(bytes: Vec<u8>) -> TracedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number_traced(&document, 0, &RenderOptions::default()).expect("render")
}

fn type3_pdf() -> Vec<u8> {
    let content = b"0 1 0 rg BT /F1 50 Tf 20 20 Td (AB) Tj ET";
    pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", content),
        b"<< /Type /Font /Subtype 8 0 R /Name /F1 /FontBBox [0 0 500 500] /FontMatrix 9 0 R /CharProcs << /A 6 0 R /B 7 0 R >> /Encoding << /Type /Encoding /Differences [65 /A 66 /B] >> /FirstChar 65 /LastChar 66 /Widths [500 500] >>".to_vec(),
        stream("", b"0 0 250 250 re f"),
        stream("", b"0 0 100 500 re f"),
        b"/Type3".to_vec(),
        b"[10 0 R 0 0 11 0 R 0 0]".to_vec(),
        b"0.002".to_vec(),
        b"0.002".to_vec(),
    ])
}

fn type0_pdf(parent_subtype: &str, descendant_subtype: &str, wmode: &str) -> Vec<u8> {
    let content = b"BT /F1 100 Tf 40 160 Td <00010002> Tj ET";
    pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", content),
        format!("<< /Type /Font /Subtype {parent_subtype} /BaseFont /Pdf2Fixture /Encoding /Identity-H /DescendantFonts [6 0 R] >>").into_bytes(),
        format!("<< /Type /Font /Subtype {descendant_subtype} /BaseFont /Pdf2Fixture /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000 /W [1 [600 600]] /WMode {wmode} >>").into_bytes(),
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4 /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 8 0 R >>".to_vec(),
        stream(&format!("/Length1 {}", FONT_PROGRAM.len()), FONT_PROGRAM),
        b"/Type0".to_vec(),
        b"/CIDFontType2".to_vec(),
        b"1".to_vec(),
    ])
}

#[test]
fn indirect_type3_subtype_and_matrix_paint_scaled_glyph_cells() {
    let rendered = render(type3_pdf());
    assert_eq!(rendered.report.to_string(), "all operators supported");
    let pixel = |x, y| rendered.canvas.pixel(x, y).expect("inside canvas");
    assert_eq!(pixel(30, 60), [0, 255, 0, 255], "first scaled glyph");
    assert_eq!(pixel(75, 60), [0, 255, 0, 255], "second scaled glyph");
    assert_eq!(pixel(55, 60), [255, 255, 255, 255], "scaled advance gap");
    assert_eq!(pixel(90, 60), [255, 255, 255, 255], "past second glyph");
}

#[test]
fn indirect_type3_subtype_and_matrix_scale_the_traced_advance() {
    let rendered = traced(type3_pdf());
    assert_eq!(rendered.glyphs.len(), 2, "both Type 3 glyphs are placed");
    let gap = rendered.glyphs[1].x - rendered.glyphs[0].x;
    assert!(
        (gap - 50.0).abs() < 0.5,
        "500 units at 50 pt through FontMatrix 0.002 advances 50 pt, got {gap}"
    );
}

#[test]
fn an_indirect_type0_subtype_dispatches_the_composite_font() {
    let rendered = traced(type0_pdf("9 0 R", "/CIDFontType2", "0"));
    assert_eq!(rendered.page.report.to_string(), "all operators supported");
    assert_eq!(rendered.glyphs.len(), 2, "both CID glyphs are placed");
    let gap = rendered.glyphs[1].x - rendered.glyphs[0].x;
    assert!((gap - 60.0).abs() < 0.5, "horizontal advance was {gap}");
}

#[test]
fn an_indirect_descendant_subtype_dispatches_the_cid_program() {
    let rendered = traced(type0_pdf("/Type0", "10 0 R", "0"));
    assert_eq!(rendered.page.report.to_string(), "all operators supported");
    assert_eq!(rendered.glyphs.len(), 2, "both CID glyphs are placed");
}

#[test]
fn an_indirect_descendant_wmode_advances_down_the_column() {
    let rendered = traced(type0_pdf("/Type0", "/CIDFontType2", "11 0 R"));
    assert_eq!(rendered.page.report.to_string(), "all operators supported");
    assert_eq!(rendered.glyphs.len(), 2, "both CID glyphs are placed");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x).abs() < 0.5,
        "vertical glyphs share x: {a:?} {b:?}"
    );
    assert!(
        (a.y - b.y - 100.0).abs() < 0.5,
        "the default vertical advance is 100 pt: {a:?} {b:?}"
    );
}
