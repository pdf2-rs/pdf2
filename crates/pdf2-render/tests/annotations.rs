//! Annotation appearance streams (12.5.5): a page whose `/Contents` is empty and
//! whose only visible content is `/Annots → /AP → /N`.
//!
//! Measured 2026-11-15: 25 of the 49 sample pages that were blank *and reported
//! nothing* have real paint operators in their file, and the three inspected are
//! this shape (`docs/RENDERING-QUALITY.md`). `tests/fixtures/annotations.pdf`
//! carries one annotation per rule: a `/Matrix` inside the appearance, an
//! `/AP /N` dictionary keyed by `/AS`, and a hidden one that must not draw.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn render(fixture: &str) -> RenderedPage {
    let bytes = std::fs::read(repo(&format!("tests/fixtures/{fixture}"))).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside the canvas")
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

#[test]
fn a_page_whose_content_is_one_appearance_stream_is_not_blank() {
    let rendered = render("annotations.pdf");
    // `/Rect [50 50 100 100]`, appearance `/BBox [0 0 10 10]` with
    // `/Matrix [2 0 0 2 0 0]` painting a 5 × 5 square: the transformed box maps
    // onto the rectangle, and the square keeps its quarter share of it.
    assert_eq!(pixel(&rendered, 62, 137), RED);
    assert_eq!(pixel(&rendered, 20, 137), WHITE, "left of the rectangle");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the appearance was drawn, not reported: {}",
        rendered.report
    );
}

#[test]
fn a_state_dictionary_picks_the_as_entry() {
    // `/AP /N << /On 6 0 R /Off 7 0 R >> /AS /On`: green, not the grey `/Off`.
    let rendered = render("annotations.pdf");
    assert_eq!(pixel(&rendered, 145, 125), GREEN);
}

#[test]
fn indirect_rect_and_bbox_are_resolved() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>",
        "<< /Length 0 >>\nstream\nendstream",
        "<< /Type /Annot /Subtype /Square /Rect 6 0 R /AP << /N 7 0 R >> >>",
        "[50 50 100 100]",
        "<< /Type /XObject /Subtype /Form /BBox 8 0 R /Length 23 >>\nstream\n1 0 0 rg 0 0 10 10 re f\nendstream",
        "[0 0 10 10]",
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
    let document = Document::open(out).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(pixel(&rendered, 75, 125), RED);
}

#[test]
fn a_hidden_annotation_draws_nothing() {
    // `/F 2` is the hidden flag (12.5.3): its blue square must never appear.
    let rendered = render("annotations.pdf");
    assert_eq!(pixel(&rendered, 75, 55), WHITE);
}

#[test]
fn an_annotation_is_not_clipped_by_page_content_graphics_state() {
    let content = "0 0 100 200 re W n 0 0 1 rg 0 0 100 200 re f";
    let objects = [
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Annots [5 0 R] >>",
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        String::from(
            "<< /Type /Annot /Subtype /Square /Rect [120 60 180 140] /F 4 \
             /AP << /N 6 0 R >> >>",
        ),
        String::from(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 23 >>\n\
             stream\n1 0 0 rg 0 0 10 10 re f\nendstream",
        ),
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
    let document = Document::open(out).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(pixel(&rendered, 50, 100), BLUE, "page content is clipped");
    assert_eq!(
        pixel(&rendered, 150, 100),
        RED,
        "the annotation is outside the page content clip and still draws"
    );
}
