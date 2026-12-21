//! A huge or non-finite dash phase must not spin the stroke renderer.
//!
//! The dash phase is reduced modulo the pattern length before the renderer
//! walks the pattern one entry at a time. Subtracting a small entry from a
//! huge phase left the phase unchanged in `f64` and looped forever on a
//! one-line content stream.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn pdf_with_content(content: &[u8]) -> Vec<u8> {
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>".to_vec(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content,
            b"\nendstream",
        ]
        .concat(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn render(content: &str) -> RenderedPage {
    let document = Document::open(pdf_with_content(content.as_bytes())).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

#[test]
fn a_huge_dash_phase_is_reduced_without_spinning() {
    let base = render("2 w 10 50 m 90 50 l [10 10] 0 d S");
    // 1e18 is exactly representable and a multiple of the 20-unit pattern, so
    // after reduction the stroke is identical to phase 0.
    let huge = render("2 w 10 50 m 90 50 l [10 10] 1000000000000000000 d S");
    assert_eq!(huge.canvas.pixels(), base.canvas.pixels());
    assert_eq!(huge.report.to_string(), "all operators supported");
}

#[test]
fn a_non_finite_dash_phase_does_not_spin() {
    let base = render("2 w 10 50 m 90 50 l [10 10] 0 d S");
    // A decimal literal beyond f64's range parses to infinity; it falls back to
    // phase 0 rather than looping the phase walk.
    let digits = "9".repeat(400);
    let infinite = render(&format!("2 w 10 50 m 90 50 l [10 10] {digits}.0 d S"));
    assert_eq!(infinite.canvas.pixels(), base.canvas.pixels());
}
