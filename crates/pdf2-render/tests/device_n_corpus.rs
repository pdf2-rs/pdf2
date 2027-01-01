//! `/DeviceN` (8.6.6.4) paint through the content stream: a two-colourant
//! space feeds both tints through its `/Function` into the alternate space,
//! and a space with no colourants is refused and reported rather than decoded
//! with a zero stride.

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

/// A one-page PDF whose `/ColorSpace` resource `/CS1` is the array in
/// `resources`. Object 5 is a two-input tint function mapping `(a, b)` to
/// `(a, 1 - b, 1)` in DeviceRGB, so its output is not the identity and both
/// colourants reach the alternate space.
fn devicen_pdf(resources: &str, content: &[u8]) -> Vec<u8> {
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
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 60 20] \
             /Contents 4 0 R /Resources {resources} >>\nendobj\n"
        )
        .as_bytes(),
    );
    pdf.stream(4, b"", content);
    pdf.stream(
        5,
        b"/FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1]",
        b"{ 1 exch sub 1 }",
    );
    pdf.finish()
}

fn render(pdf: Vec<u8>) -> pdf2_render::Result<RenderedPage> {
    let document = Document::open(pdf).expect("open");
    render_page_number(&document, 0, &RenderOptions::default())
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

#[test]
fn two_colourant_devicen_paints_through_its_tint_function() {
    let pdf = devicen_pdf(
        "<< /ColorSpace << /CS1 [/DeviceN [/A /B] /DeviceRGB 5 0 R] >> >>",
        b"/CS1 cs 0 0 scn 0 0 20 20 re f /CS1 cs 1 1 scn 20 0 20 20 re f /CS1 cs 0 1 scn 40 0 20 20 re f",
    );
    let rendered = render(pdf).expect("render");
    assert!(
        rendered.report.unsupported.is_empty(),
        "a two-colourant /DeviceN must paint without reporting: {}",
        rendered.report
    );
    // The tint function maps (a, b) to (a, 1 - b, 1): each region is the
    // function's output, not the raw tints, so both colourants are consumed.
    assert_eq!(
        pixel(&rendered, 10, 10),
        [0, 255, 255, 255],
        "tint (0, 0) is cyan"
    );
    assert_eq!(
        pixel(&rendered, 30, 10),
        [255, 0, 255, 255],
        "tint (1, 1) is magenta"
    );
    assert_eq!(
        pixel(&rendered, 50, 10),
        [0, 0, 255, 255],
        "tint (0, 1) is blue"
    );
}

#[test]
fn devicen_without_colourants_is_refused() {
    let pdf = devicen_pdf(
        "<< /ColorSpace << /CS1 [/DeviceN [] /DeviceRGB 5 0 R] >> >>",
        b"/CS1 cs 0 0 scn 0 0 20 20 re f",
    );
    let rendered = render(pdf).expect("render");
    assert_eq!(
        rendered.report.unsupported.get("cs:CS1"),
        Some(&1),
        "an empty /DeviceN must be refused and reported: {}",
        rendered.report
    );
    // The fill keeps the initial black: the refused space never reached the
    // tint function, which would have painted cyan at tint (0, 0).
    assert_eq!(pixel(&rendered, 10, 10), [0, 0, 0, 255]);
}
