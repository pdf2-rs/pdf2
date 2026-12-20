//! Inline images (`8.9.7`): `BI` … `ID` … `EI` in a content stream.
//!
//! The tests build their own one-page PDFs so the inline dictionary can use the
//! abbreviations of Table 93 and the payload can carry bytes that look like an
//! `EI` operator.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

const PAGE: u32 = 20;

fn pdf(content: &[u8]) -> Vec<u8> {
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE} {PAGE}] /Contents 4 0 R >>")
            .into_bytes(),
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

fn render(content: &[u8]) -> RenderedPage {
    let document = Document::open(pdf(content)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

fn image_content(prefix: &[u8], payload: &[u8], suffix: &[u8]) -> Vec<u8> {
    [prefix, payload, suffix].concat()
}

#[test]
fn unfiltered_rgb_image_paints_at_scale() {
    let pixels = [
        255, 0, 0, 0, 255, 0, // red, green
        0, 0, 255, 255, 255, 255, // blue, white
    ];
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 2 /H 2 /BPC 8 /CS /RGB ID ",
        &pixels,
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert!(rendered.report.painted >= 1);
    // Image space's first row is the top one; 2 pixels drawn 8x8 are 4x4 each.
    assert_eq!(pixel(&rendered, 2, 2), [255, 0, 0, 255], "top-left red");
    assert_eq!(pixel(&rendered, 6, 2), [0, 255, 0, 255], "top-right green");
    assert_eq!(pixel(&rendered, 2, 6), [0, 0, 255, 255], "bottom-left blue");
    assert_eq!(
        pixel(&rendered, 6, 6),
        [255, 255, 255, 255],
        "bottom-right white"
    );
    assert_eq!(
        pixel(&rendered, 12, 12),
        [255, 255, 255, 255],
        "outside stays blank"
    );
}

#[test]
fn flate_compressed_rgb_image_paints() {
    let pixels = [
        255, 0, 0, 0, 255, 0, // red, green
        0, 0, 255, 255, 255, 255, // blue, white
    ];
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&pixels, 6);
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID ",
        &compressed,
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(pixel(&rendered, 2, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&rendered, 6, 2), [0, 255, 0, 255]);
    assert_eq!(pixel(&rendered, 2, 6), [0, 0, 255, 255]);
    assert_eq!(pixel(&rendered, 6, 6), [255, 255, 255, 255]);
}

#[test]
fn ascii_hex_compressed_image_accepts_full_names() {
    let content = b"q 20 0 0 20 0 0 cm\nBI \
        /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB \
        /Filter /ASCIIHexDecode ID FF0000> EI Q\n";
    let rendered = render(content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(pixel(&rendered, 10, 10), [255, 0, 0, 255]);
}

#[test]
fn image_mask_paints_its_zero_samples_in_the_fill_colour() {
    // 2×1 one-bit stencil: sample 0 paints, sample 1 is transparent (8.9.6.1).
    let content = image_content(
        b"1 0 0 rg q 8 0 0 8 0 12 cm\nBI /W 2 /H 1 /BPC 1 /IM true ID ",
        &[0x40],
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(
        pixel(&rendered, 2, 2),
        [255, 0, 0, 255],
        "sample 0 paints red"
    );
    assert_eq!(
        pixel(&rendered, 6, 2),
        [255, 255, 255, 255],
        "sample 1 leaves the page"
    );
}

#[test]
fn decode_inverts_a_one_bit_gray_inline_image() {
    // 2×1 one-bit gray: sample 0 maps to 1 (white), sample 1 to 0 (black).
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 2 /H 1 /BPC 1 /CS /G /D [1 0] ID ",
        &[0x40],
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(
        pixel(&rendered, 2, 2),
        [255, 255, 255, 255],
        "sample 0 is white"
    );
    assert_eq!(pixel(&rendered, 6, 2), [0, 0, 0, 255], "sample 1 is black");
}

#[test]
fn ei_like_bytes_inside_the_payload_do_not_end_the_image() {
    // Each pixel is the byte sequence `" EI "` without the closing quote: the
    // raw data contains ` EI ` three times, and only the operator after the
    // declared 12 bytes ends the image.
    let pixels = [
        0x20, b'E', b'I', 0x20, b'E', b'I', 0x20, b'E', b'I', 0x20, b'E', b'I',
    ];
    let content = image_content(
        b"q 16 0 0 8 0 12 cm\nBI /W 4 /H 1 /BPC 8 /CS /RGB ID ",
        &pixels,
        b"\nEI Q\n1 0 0 rg 16 0 4 8 re f\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(pixel(&rendered, 2, 2), [0x20, 0x45, 0x49, 255]);
    assert_eq!(pixel(&rendered, 14, 6), [0x20, 0x45, 0x49, 255]);
    assert_eq!(
        pixel(&rendered, 18, 14),
        [255, 0, 0, 255],
        "the operator after EI ran"
    );
}

#[test]
fn unsupported_inline_filter_reports_a_note_and_keeps_painting() {
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 1 /H 1 /BPC 8 /CS /RGB /F /JPXDecode ID ",
        b"notjpx",
        b" EI Q\n1 0 0 rg 0 0 20 20 re f\n",
    );
    let rendered = render(&content);
    assert_eq!(
        rendered.report.unsupported.get("BI:filter"),
        Some(&1),
        "the unsupported codec is named: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 10, 10),
        [255, 0, 0, 255],
        "content continues after EI"
    );
}
