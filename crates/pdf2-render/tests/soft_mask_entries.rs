//! `/ExtGState /SMask` entries that are indirect or null.
//!
//! Dictionary values may be indirect objects (7.3.9), and a null entry is
//! equivalent to an absent one. The soft-mask reader read `/S`, the entries of
//! `/BC` and `/TR` as direct values only, so an indirect `/Alpha` fell back to
//! luminosity, an indirect `/BC` colour was refused and `/BC null` or
//! `/TR null` made `gs` report an unsupported state instead of applying the
//! mask with the table defaults.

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

fn render(objects: &[&str]) -> RenderedPage {
    let document = Document::open(pdf(objects)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn stream(body: &str) -> String {
    format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len())
}

fn form(body: &str) -> String {
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    )
}

const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>";
const CONTENT: &str = "/GS gs 1 0 0 rg 10 10 80 80 re f\n";

#[test]
fn an_indirect_soft_mask_subtype_selects_alpha() {
    // The mask group paints opaque red, so an Alpha mask is 1 everywhere and
    // the red rectangle stays opaque. Falling back to Luminosity would dim it
    // against the white page.
    let rendered = render(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        PAGE,
        &stream(CONTENT),
        "<< /Type /ExtGState /SMask << /S 6 0 R /G 7 0 R >> >>",
        "/Alpha",
        &form("1 0 0 rg 0 0 100 100 re f\n"),
    ]);
    assert_eq!(
        rendered.canvas.pixel(50, 50).expect("pixel"),
        [255, 0, 0, 255],
        "an indirect `/S /Alpha` is honoured: {}",
        rendered.report
    );
    assert_eq!(rendered.report.to_string(), "all operators supported");
}

#[test]
fn indirect_soft_mask_backdrop_entries_are_resolved() {
    // A black luminosity mask group over the black `/BC` backdrop has
    // luminosity 0, hiding the red rectangle. The colour entries are indirect.
    let rendered = render(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        PAGE,
        &stream(CONTENT),
        "<< /Type /ExtGState /SMask << /S /Luminosity /G 7 0 R /BC [6 0 R 6 0 R 6 0 R] >> >>",
        "0",
        &form("0 0 100 100 re f\n"),
    ]);
    assert_eq!(
        rendered.canvas.pixel(50, 50).expect("pixel"),
        [255, 255, 255, 255],
        "the indirect black `/BC` hides the shape: {}",
        rendered.report
    );
    assert!(
        !rendered.report.to_string().contains("gs"),
        "the mask is applied, not reported: {}",
        rendered.report
    );
}

#[test]
fn a_null_soft_mask_backdrop_is_the_black_default() {
    // `/BC null` is absent, so the luminosity backdrop defaults to black and
    // the black mask group hides the red rectangle.
    let rendered = render(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        PAGE,
        &stream(CONTENT),
        "<< /Type /ExtGState /SMask << /S /Luminosity /G 6 0 R /BC null >> >>",
        &form("0 0 100 100 re f\n"),
    ]);
    assert_eq!(
        rendered.canvas.pixel(50, 50).expect("pixel"),
        [255, 255, 255, 255],
        "a null `/BC` uses the black default: {}",
        rendered.report
    );
    assert!(
        !rendered.report.to_string().contains("gs"),
        "the mask is applied, not reported: {}",
        rendered.report
    );
}

#[test]
fn a_null_soft_mask_transfer_function_is_identity() {
    // `/TR null` is absent, so the mask passes through unchanged: an empty
    // mask group over a white `/BC` backdrop shows the red rectangle.
    let rendered = render(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        PAGE,
        &stream(CONTENT),
        "<< /Type /ExtGState /SMask << /S /Luminosity /G 6 0 R /BC [1 1 1] /TR null >> >>",
        &form(""),
    ]);
    assert_eq!(
        rendered.canvas.pixel(50, 50).expect("pixel"),
        [255, 0, 0, 255],
        "a null `/TR` is the identity: {}",
        rendered.report
    );
    assert_eq!(rendered.report.to_string(), "all operators supported");
}
