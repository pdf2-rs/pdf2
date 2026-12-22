//! 16-bits-per-component images (8.9.5.2, table 105): a sample is two bytes,
//! big-endian, normalised by 65535 rather than 255.
//!
//! The fixture is a 2×2 `/DeviceRGB` image at 16 bits per component. The proof
//! is that a full-scale sample reads as 1.0 and a half-scale sample as 0.5, where
//! an 8-bit reader would misread the two bytes as two samples.

use pdf2::Document;
use pdf2::{Object, ObjectId};
use pdf2_render::{Image, RenderOptions, RenderedPage, render_page_number};

/// A one-page PDF whose only image is a 2×2 `/DeviceRGB` 16-bpc image with the
/// given pixel bytes (two per component, big-endian).
fn pdf(pixels: &[u8]) -> Vec<u8> {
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
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 16 /Length {} >>\nstream\n",
            pixels.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(pixels);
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

fn render(pdf: Vec<u8>) -> RenderedPage {
    let document = Document::open(pdf).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

#[test]
fn a_sixteen_bit_sample_is_read_big_endian() {
    // Top-left pixel is full red (65535, 0, 0); top-right is half red (32768, 0,
    // 0). The image is 2×2 drawn over the whole 20×20 page, so each pixel is a
    // 10×10 block: top-left at (5, 5), top-right at (15, 5).
    // 65535 = 0xFF 0xFF; 32768 = 0x80 0x00; 0 = 0x00 0x00.
    let pixels = [
        0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, // red, green=0, blue=0 (full)
        0x80, 0x00, 0x00, 0x00, 0x00, 0x00, // half red
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // black
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // black
    ];
    let rendered = render(pdf(&pixels));
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the 16-bit image draws: {}",
        rendered.report
    );
    // Full red: (255, 0, 0).
    assert_eq!(pixel(&rendered, 5, 5), [255, 0, 0, 255], "full red");
    // Half red: 32768/65535 = 0.5, so red is 128 (0.5 * 255 rounded).
    assert_eq!(pixel(&rendered, 15, 5), [128, 0, 0, 255], "half red");
}

#[test]
fn a_sixteen_bit_image_without_a_colour_key_decodes() {
    // The decoder accepts a 16-bit image and produces width × height pixels.
    let pixels = [0xFF; 24]; // 2×2×3 components × 2 bytes
    let document = Document::open(pdf(&pixels)).expect("open");
    let Object::Stream(stream) = document.get_object_by_number(5).expect("image") else {
        panic!("not a stream");
    };
    let image = Image::from_stream(&document, &stream, Some(ObjectId::new(5, 0))).expect("decode");
    assert_eq!(image.width(), 2);
    assert_eq!(image.height(), 2);
}

#[test]
fn a_colour_key_on_a_sixteen_bit_image_compares_full_samples() {
    // The key compares the whole big-endian 16-bit sample: pure red (65535, 0,
    // 0) is hidden, while green paints. Before the key held 16-bit values this
    // image was refused instead of decoded.
    let mut pixels = [0_u8; 24];
    pixels[..6].copy_from_slice(&[0xFF, 0xFF, 0, 0, 0, 0]); // red: keyed
    pixels[6..12].copy_from_slice(&[0, 0, 0xFF, 0xFF, 0, 0]); // green: paints
    let rendered = render(pdf_with_key(&pixels));
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the 16-bit keyed image decodes: {}",
        rendered.report
    );
    assert_eq!(pixel(&rendered, 5, 5), [255, 255, 255, 255], "red hidden");
    assert_eq!(pixel(&rendered, 15, 5), [0, 255, 0, 255], "green paints");
}

/// A 2×2 16-bpc image carrying a colour /Mask array.
fn pdf_with_key(pixels: &[u8]) -> Vec<u8> {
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
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 16 /Length {} /Mask [65535 65535 0 0 0 0] >>\nstream\n",
            pixels.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(pixels);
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
