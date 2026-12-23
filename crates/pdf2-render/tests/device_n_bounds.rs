//! `/DeviceN` spaces with more than four colourants (8.6.6.5) must not index
//! past the renderer's device-component scratch buffers, and one without any
//! colourant must be refused rather than decoded with a zero stride.

use std::collections::BTreeMap;

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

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

/// A one-page PDF whose `/DeviceN` space has five colourants and whose
/// function maps any tint to pure red. Object 5 is the function, object 6 the
/// first image.
fn devicen_pdf(resources: &str, content: &[u8], images: &[(usize, &[u8], &[u8])]) -> Vec<u8> {
    let mut pdf = Pdf::new();
    pdf.offsets.insert(1, pdf.out.len());
    pdf.out
        .extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    pdf.offsets.insert(2, pdf.out.len());
    pdf.out
        .extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
    pdf.offsets.insert(3, pdf.out.len());
    pdf.out.extend_from_slice(
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] \
             /Contents 4 0 R /Resources {resources} >>\nendobj\n"
        )
        .as_bytes(),
    );
    pdf.stream(4, b"", content);
    pdf.stream(
        5,
        b"/FunctionType 4 /Domain [0 1 0 1 0 1 0 1 0 1] /Range [0 1 0 1 0 1]",
        b"{ pop pop pop pop pop 1 0 0 }",
    );
    for (number, dict, data) in images {
        pdf.stream(*number, dict, data);
    }
    pdf.finish()
}

fn render(pdf: Vec<u8>) -> pdf2_render::Result<RenderedPage> {
    let document = Document::open(pdf).expect("open");
    render_page_number(&document, 0, &RenderOptions::default())
}

fn red_at_center(rendered: &RenderedPage) {
    assert_eq!(
        rendered.canvas.pixel(10, 10).expect("in bounds"),
        [255, 0, 0, 255]
    );
}

const DEVICEN: &str = "[/DeviceN [/A /B /C /D /E] /DeviceRGB 5 0 R]";

fn image_dict(extra: &str) -> Vec<u8> {
    format!(
        "/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 \
         /ColorSpace {DEVICEN} {extra}"
    )
    .into_bytes()
}

#[test]
fn five_component_devicen_image_paints_red() {
    let data = [255, 0, 0, 0, 0].repeat(4);
    let pdf = devicen_pdf(
        "<< /XObject << /Im1 6 0 R >> >>",
        b"q 20 0 0 20 0 0 cm /Im1 Do Q",
        &[(6, &image_dict(""), &data)],
    );
    let rendered = render(pdf).expect("render");
    red_at_center(&rendered);
}

#[test]
fn five_component_devicen_colour_key_does_not_panic() {
    let data = [255, 0, 0, 0, 0].repeat(4);
    let mask = "/Mask [0 0 0 0 0 0 0 0 0 0]";
    let pdf = devicen_pdf(
        "<< /XObject << /Im1 6 0 R >> >>",
        b"q 20 0 0 20 0 0 cm /Im1 Do Q",
        &[(6, &image_dict(mask), &data)],
    );
    let rendered = render(pdf).expect("render");
    red_at_center(&rendered);
}

#[test]
fn five_component_devicen_sixteen_bit_image_paints_red() {
    let data = [255_u8, 255, 0, 0, 0, 0, 0, 0, 0, 0].repeat(4);
    let dict = b"/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 16 /ColorSpace [/DeviceN [/A /B /C /D /E] /DeviceRGB 5 0 R]";
    let pdf = devicen_pdf(
        "<< /XObject << /Im1 6 0 R >> >>",
        b"q 20 0 0 20 0 0 cm /Im1 Do Q",
        &[(6, dict, &data)],
    );
    let rendered = render(pdf).expect("render");
    red_at_center(&rendered);
}

#[test]
fn five_component_devicen_downscaled_image_paints_red() {
    let data = [255, 0, 0, 0, 0].repeat(64);
    let dict = b"/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 /ColorSpace [/DeviceN [/A /B /C /D /E] /DeviceRGB 5 0 R]";
    let pdf = devicen_pdf(
        "<< /XObject << /Im1 6 0 R >> >>",
        b"q 2 0 0 2 9 9 cm /Im1 Do Q",
        &[(6, dict, &data)],
    );
    let rendered = render(pdf).expect("render");
    red_at_center(&rendered);
}

#[test]
fn indexed_colour_over_five_component_devicen_paints_red() {
    let pdf = devicen_pdf(
        "<< /ColorSpace << /CS1 [/Indexed [/DeviceN [/A /B /C /D /E] /DeviceRGB 5 0 R] 1 <0000000000FF00000000>] >> >>",
        b"/CS1 cs 0 scn 0 0 20 20 re f",
        &[],
    );
    let rendered = render(pdf).expect("render");
    red_at_center(&rendered);
}

#[test]
fn devicen_without_colourants_is_refused() {
    let data = [255, 0, 0, 0, 0].repeat(4);
    let pdf = devicen_pdf(
        "<< /XObject << /Im1 6 0 R >> >>",
        b"q 20 0 0 20 0 0 cm /Im1 Do Q",
        &[(
            6,
            b"/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace [/DeviceN [] /DeviceRGB 5 0 R]",
            &data,
        )],
    );
    let rendered = render(pdf).expect("render");
    assert_eq!(
        rendered.report.unsupported.get("Do"),
        Some(&1),
        "an empty /DeviceN must be refused and reported: {}",
        rendered.report
    );
    assert_eq!(
        rendered.canvas.pixel(10, 10).expect("in bounds"),
        [255, 255, 255, 255]
    );
}
