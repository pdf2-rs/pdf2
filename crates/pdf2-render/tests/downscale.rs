//! A large 8-bit image drawn tiny sums its samples past `u32::MAX`: a
//! 5000×5000 `/DeviceGray` image holds 6_375_000_000 sample value even when
//! every sample is only 254. The streaming downscale must accumulate in `u64`
//! like the whole-image path, or it panics on overflow in debug builds and
//! wraps to a dark value in release. The whole-image path is reached here by
//! adding a `/Mask` colour key that matches no sample, and is the reference
//! for the painted pixel.

use std::collections::BTreeMap;

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

/// A minimal one-page PDF with one image XObject, built by hand so the image
/// dictionary can carry the `/Mask` that selects the whole-image path.
struct Pdf {
    out: Vec<u8>,
    offsets: BTreeMap<usize, usize>,
}

impl Pdf {
    fn new() -> Self {
        Self {
            out: b"%PDF-2.0\n".to_vec(),
            offsets: BTreeMap::new(),
        }
    }

    fn object(&mut self, number: usize, body: &[u8]) {
        self.offsets.insert(number, self.out.len());
        self.out
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.out.extend_from_slice(body);
        self.out.extend_from_slice(b"\nendobj\n");
    }

    fn stream(&mut self, number: usize, dict: &[u8], data: &[u8]) {
        self.offsets.insert(number, self.out.len());
        self.out
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.out.extend_from_slice(
            format!(
                "<< {} /Length {} >>\nstream\n",
                String::from_utf8_lossy(dict),
                data.len()
            )
            .as_bytes(),
        );
        self.out.extend_from_slice(data);
        self.out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    fn finish(mut self) -> Vec<u8> {
        let size = self.offsets.keys().copied().max().unwrap_or(0) + 1;
        let xref = self.out.len();
        self.out
            .extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
        self.out.extend_from_slice(b"0000000000 65535 f \n");
        for number in 1..size {
            match self.offsets.get(&number) {
                Some(offset) => self
                    .out
                    .extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
                None => self.out.extend_from_slice(b"0000000000 00000 f \n"),
            }
        }
        self.out.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        self.out
    }
}

/// Both images are large enough that every target cell's sum is past
/// `u32::MAX` even though each sample is only 254: 5000² × 254 for gray and
/// 4113² × 254 per component for RGB.
const GRAY: (u32, u32) = (5000, 5000);
const RGB: (u32, u32) = (4113, 4113);

/// Every sample is 254, so the box-filtered average is 254 and the white
/// page background (255) is a distinct value: a decode that paints nothing
/// cannot satisfy the assertion.
fn samples(components: usize, width: u32, height: u32) -> Vec<u8> {
    vec![254_u8; width as usize * height as usize * components]
}

/// One page whose whole 1×1 media box is covered by the image, so the image
/// is drawn at a single device pixel and decoded through the streaming
/// downscale. `mask` is appended to the image dictionary when present.
fn document(width: u32, height: u32, components: usize, mask: Option<&str>) -> Vec<u8> {
    let data = samples(components, width, height);
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
    let colour_space = if components == 1 {
        "DeviceGray"
    } else {
        "DeviceRGB"
    };
    let mask = mask.map_or_else(String::new, |mask| format!(" {mask}"));
    let mut pdf = Pdf::new();
    pdf.object(1, b"<< /Type /Catalog /Pages 2 0 R >>");
    pdf.object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1 1] /Contents 4 0 R \
          /Resources << /XObject << /Im1 5 0 R >> >> >>",
    );
    pdf.stream(4, b"", b"q 1 0 0 1 0 0 cm /Im1 Do Q");
    let dict = format!(
        "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
         /ColorSpace /{colour_space} /BitsPerComponent 8 /Filter /FlateDecode{mask}"
    );
    pdf.stream(5, dict.as_bytes(), &compressed);
    pdf.finish()
}

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open authored PDF");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

/// The whole-image path's box-filtered average: the samples summed in `u64`,
/// remapped through the identity `/Decode` and rounded to a byte.
fn average_byte(data: &[u8]) -> u8 {
    let total: u64 = data.iter().map(|&sample| u64::from(sample)).sum();
    let average = total as f64 / data.len() as f64;
    ((average / 255.0).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn assert_painted(rendered: &RenderedPage, expected: u8) {
    assert_eq!(
        rendered.report.unsupported_total(),
        0,
        "the image must paint, not be reported unsupported: {}",
        rendered.report
    );
    assert_eq!(
        rendered.canvas.pixel(0, 0),
        Some([expected, expected, expected, 255]),
        "the painted pixel must be the box-filtered average"
    );
}

#[test]
fn gray_image_drawn_at_one_pixel_matches_the_whole_image_box_filter() {
    let (width, height) = GRAY;
    let expected = average_byte(&samples(1, width, height));
    // No /Mask: the streaming downscale sums row by row into the target grid.
    let streaming = render(document(width, height, 1, None));
    // A /Mask key of [255 255] matches no sample (every sample is 254), so the
    // whole-image path decodes and box-filters with its u64 sums.
    let whole = render(document(width, height, 1, Some("/Mask [255 255]")));
    assert_painted(&streaming, expected);
    assert_painted(&whole, expected);
    assert_eq!(
        streaming.canvas.pixel(0, 0),
        whole.canvas.pixel(0, 0),
        "the streaming and whole-image paths must agree"
    );
}

#[test]
fn rgb_image_drawn_at_one_pixel_matches_the_whole_image_box_filter() {
    let (width, height) = RGB;
    let expected = average_byte(&samples(3, width, height));
    let streaming = render(document(width, height, 3, None));
    let whole = render(document(
        width,
        height,
        3,
        Some("/Mask [255 255 255 255 255 255]"),
    ));
    assert_painted(&streaming, expected);
    assert_painted(&whole, expected);
    assert_eq!(
        streaming.canvas.pixel(0, 0),
        whole.canvas.pixel(0, 0),
        "the streaming and whole-image paths must agree"
    );
}
