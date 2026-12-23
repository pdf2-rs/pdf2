//! `/ExtGState` entries whose value is null (7.3.9: equivalent to absent) and
//! a `/BM` array whose names are indirect objects.
//!
//! A null entry must leave the current graphics state alone instead of
//! resetting it to the default, and it must not make `gs` give up on the rest
//! of the dictionary. An array chosen as a blend mode uses the first
//! recognized name even when the entries are indirect objects.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn pdf(objects: &[&str]) -> Vec<u8> {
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

fn render_bytes(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside the canvas")
}

fn stream(body: &str) -> String {
    format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len())
}

#[test]
fn null_gstate_entries_are_absent_not_resets() {
    // GS1 sets `/ca 0.5`. GS2 says `/ca null`: the alpha must stay at 0.5, so
    // the left square is half red over white. GS3 says `/BM null` followed by
    // `/ca 0.25`: the null blend mode is absent, and the state after it still
    // applies, so the right square is a quarter red.
    let content = "1 1 1 rg 0 0 100 100 re f\nq /GS1 gs /GS2 gs 1 0 0 rg 10 10 30 30 re f Q\nq /GS3 gs 1 0 0 rg 50 50 30 30 re f Q\n";
    let document = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /ExtGState << /GS1 5 0 R /GS2 6 0 R /GS3 7 0 R >> >> /Contents 4 0 R >>",
        &stream(content),
        "<< /Type /ExtGState /ca 0.5 >>",
        "<< /Type /ExtGState /ca null >>",
        "<< /Type /ExtGState /BM null /ca 0.25 >>",
    ]);
    let rendered = render_bytes(document);
    // PDF y=25 maps to canvas row 100-PDF y; the rects are centred at (25,25)
    // and (65,65), so their canvas rows are 75 and 35.
    assert_eq!(
        pixel(&rendered, 25, 75),
        [255, 128, 128, 255],
        "`/ca null` leaves the inherited 0.5 alpha: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 65, 35),
        [255, 191, 191, 255],
        "`/BM null` does not abort the rest of the state: {}",
        rendered.report
    );
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "null entries are absent, not unsupported: {}",
        rendered.report
    );
}

#[test]
fn non_numeric_gstate_alpha_entries_are_ignored() {
    // GS1 sets `/ca 0.5`. GS2 says `/ca (bad)` and `/CA (bad)`: present
    // non-numeric values are ignored (like null), leaving the inherited 0.5
    // fill alpha rather than resetting it to 1.0.
    let content = "1 1 1 rg 0 0 100 100 re f\nq /GS1 gs /GS2 gs 1 0 0 rg 10 10 30 30 re f Q\n";
    let document = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /ExtGState << /GS1 5 0 R /GS2 6 0 R >> >> /Contents 4 0 R >>",
        &stream(content),
        "<< /Type /ExtGState /ca 0.5 >>",
        "<< /Type /ExtGState /ca (bad) /CA (bad) >>",
    ]);
    let rendered = render_bytes(document);
    assert_eq!(
        pixel(&rendered, 25, 75),
        [255, 128, 128, 255],
        "wrong-type `/ca` leaves the inherited 0.5 alpha: {}",
        rendered.report
    );
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "wrong-type alpha entries are ignored: {}",
        rendered.report
    );
}

#[test]
fn an_indirect_blend_mode_array_entry_is_resolved() {
    // The page paints cyan and then red over it with `/BM [/Bogus /Multiply]`,
    // both names held in indirect objects. The first recognized mode is
    // Multiply, giving black; failing to follow the references left the blend
    // Normal and the red opaque.
    let content = "0 1 1 rg 20 20 40 40 re f\n/GS gs 1 0 0 rg 20 20 40 40 re f\n";
    let document = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>",
        &stream(content),
        "<< /Type /ExtGState /BM [6 0 R 7 0 R] >>",
        "/Bogus",
        "/Multiply",
    ]);
    let rendered = render_bytes(document);
    assert_eq!(
        pixel(&rendered, 40, 60),
        [0, 0, 0, 255],
        "the indirect `/Multiply` entry is the chosen blend mode: {}",
        rendered.report
    );
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the blend mode is honoured: {}",
        rendered.report
    );
}
