//! Image dictionary scalars that are indirect objects (7.3.9, Table 89).
//!
//! `/Width`, `/Height`, `/BitsPerComponent` and `/Interpolate` may be references
//! like any dictionary value; the decoder read them directly and treated an
//! indirect image as malformed, leaving the page blank.

use std::cell::RefCell;
use std::rc::Rc;

use pdf2::Document;
use pdf2_render::{
    IMAGE_CACHE_BUDGET_BYTES, ImageCache, RenderOptions, RenderedPage, render_page_number,
    render_page_number_cached,
};

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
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

fn render(objects: &[Vec<u8>]) -> RenderedPage {
    let document = Document::open(pdf(objects)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\nendstream");
    body
}

const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im 4 0 R >> >> /Contents 5 0 R >>";

#[test]
fn indirect_dimensions_and_bit_depth_decode_an_rgb_image() {
    let pixels = [255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0];
    let rendered = render(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        PAGE.as_bytes().to_vec(),
        stream(
            "/Type /XObject /Subtype /Image /Width 6 0 R /Height 7 0 R \
             /BitsPerComponent 8 0 R /ColorSpace /DeviceRGB",
            &pixels,
        ),
        stream("", b"q 100 0 0 100 50 50 cm /Im Do Q"),
        b"2".to_vec(),
        b"2".to_vec(),
        b"8".to_vec(),
    ]);
    assert_eq!(
        rendered.canvas.pixel(100, 100).expect("pixel"),
        [255, 0, 0, 255],
        "the 2x2 red image was not painted"
    );
}

#[test]
fn indirect_bit_depth_selects_a_one_bit_image() {
    let rendered = render(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        PAGE.as_bytes().to_vec(),
        stream(
            "/Type /XObject /Subtype /Image /Width 2 /Height 2 \
             /BitsPerComponent 6 0 R /ColorSpace /DeviceGray",
            &[0x00, 0x00],
        ),
        stream("", b"q 100 0 0 100 50 50 cm /Im Do Q"),
        b"1".to_vec(),
    ]);
    assert_eq!(
        rendered.canvas.pixel(100, 100).expect("pixel"),
        [0, 0, 0, 255],
        "the 1-bit black image was not painted"
    );
}

#[test]
fn a_cached_image_with_indirect_mask_entries_decodes_once() {
    let width = 1025_usize;
    let pixels = [255, 0, 0].repeat(width);
    let mask: Vec<u8> = (0..width)
        .map(|x| if x < width / 2 { 0 } else { 255 })
        .collect();
    let document = Document::open(pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        PAGE.as_bytes().to_vec(),
        stream(
            "/Type /XObject /Subtype /Image /Width 1025 /Height 1 \
             /BitsPerComponent 7 0 R /ColorSpace /DeviceRGB /SMask 6 0 R",
            &pixels,
        ),
        stream("", b"q 100 0 0 100 50 50 cm /Im Do Q"),
        stream(
            "/Type /XObject /Subtype /Image /Width 1025 /Height 1 \
             /BitsPerComponent 8 /ColorSpace /DeviceGray",
            &mask,
        ),
        b"8".to_vec(),
    ]))
    .expect("open");
    let cache = Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)));
    let first = render_page_number_cached(&document, 0, &RenderOptions::default(), &cache)
        .expect("first render");
    let second = render_page_number_cached(&document, 0, &RenderOptions::default(), &cache)
        .expect("second render");
    assert_eq!((cache.borrow().misses(), cache.borrow().hits()), (1, 1));
    assert_eq!(first.canvas.pixels(), second.canvas.pixels());
    assert_eq!(first.canvas.pixel(75, 100), Some([255, 255, 255, 255]));
    assert_eq!(first.canvas.pixel(125, 100), Some([255, 0, 0, 255]));
}
