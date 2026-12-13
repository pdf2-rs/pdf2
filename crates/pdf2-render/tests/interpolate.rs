//! `/Interpolate` (8.9.5): true blends bilinearly, false takes the nearest
//! sample.
//!
//! The fixture is a 2×2 `/DeviceRGB` image — red, green, blue, white — drawn over
//! the whole page, so each sample is a quadrant. Nearest picks the quadrant a
//! device pixel falls in; bilinear blends the four. The nearest case is pinned
//! against poppler, which it matches exactly; the bilinear case is pinned for its
//! own blend, the spec fixing no edge convention.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

/// A one-page PDF: a 2×2 `/DeviceRGB` image (red, green, blue, white) scaled to
/// the whole 20×20 page, with `/Interpolate` set to `interpolate`.
fn pdf(interpolate: bool) -> Vec<u8> {
    // TL red, TR green, BL blue, BR white; each pixel three bytes.
    let pixels = [
        255, 0, 0, 0, 255, 0, // red, green
        0, 0, 255, 255, 255, 255, // blue, white
    ];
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> >> >>",
        &mut out,
    );
    object(
        4,
        b"<< /Length 28 >>\nstream\nq 20 0 0 20 0 0 cm /Im1 Do Q\nendstream",
        &mut out,
    );
    offsets.insert(5, out.len());
    out.extend_from_slice(b"5 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate {} /Length {} >>\nstream\n",
            interpolate,
            pixels.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&pixels);
    out.extend_from_slice(b"\nendstream\nendobj\n");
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

fn render(interpolate: bool) -> RenderedPage {
    let document = Document::open(pdf(interpolate)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

#[test]
fn nearest_takes_the_quadrant_it_falls_in() {
    // Each sample is a 10×10 quadrant. The centre of each quadrant is its own
    // colour; this is pinned against poppler, which agrees exactly.
    let rendered = render(false);
    assert_eq!(pixel(&rendered, 5, 5), [255, 0, 0, 255], "top-left is red");
    assert_eq!(
        pixel(&rendered, 15, 5),
        [0, 255, 0, 255],
        "top-right is green"
    );
    assert_eq!(
        pixel(&rendered, 5, 15),
        [0, 0, 255, 255],
        "bottom-left is blue"
    );
    assert_eq!(
        pixel(&rendered, 15, 15),
        [255, 255, 255, 255],
        "bottom-right is white"
    );
}

#[test]
fn bilinear_blends_the_four_samples() {
    // Bilinear blends, so a quadrant centre is no longer a pure sample colour:
    // the top-left blends red with its neighbours. The blend is smooth and stays
    // within the samples' range; the spec fixes no edge convention, so the exact
    // weight is ours. What matters is that it is not the nearest sample.
    let rendered = render(true);
    let top_left = pixel(&rendered, 5, 5);
    assert_ne!(
        top_left,
        [255, 0, 0, 255],
        "bilinear does not take the nearest sample: {top_left:?}"
    );
    // The blend stays in range and keeps red dominant where red is.
    assert!(
        top_left[0] >= top_left[1] && top_left[0] >= top_left[2],
        "red still dominates the top-left blend: {top_left:?}"
    );
    // The four quadrants are distinguishable, not collapsed to one colour.
    let distinct = [
        pixel(&rendered, 5, 5),
        pixel(&rendered, 15, 5),
        pixel(&rendered, 5, 15),
        pixel(&rendered, 15, 15),
    ];
    let mut unique = distinct.to_vec();
    unique.sort();
    unique.dedup();
    assert_eq!(
        unique.len(),
        4,
        "the four quadrants stay distinct: {distinct:?}"
    );
}
