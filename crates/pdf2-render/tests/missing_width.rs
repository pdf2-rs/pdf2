//! A simple font's `/MissingWidth` (9.2.4) is the advance for a code the
//! `/Widths` array does not cover: below `/FirstChar`, above the last entry, or
//! in a hole the array leaves. Codes the array does cover keep their own width.
//!
//! The page is built here rather than read from a fixture so the width table,
//! the descriptor and the drawn string can be varied independently. Each string
//! is `A`, a code under test, `A`, and `/Differences` maps that middle code to
//! the glyph name `/space`, which paints no ink. The distance between the two
//! `A` runs is therefore the sum of the two advances alone: no side bearing of
//! one glyph can be confused with that of the other.

use std::collections::BTreeMap;

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

/// A minimal one-page PDF writer: objects are appended in number order and the
/// xref table is written at the end.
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

/// A one-page PDF whose only font is a simple Type 1 face. `differences` is the
/// `/Differences` array verbatim, `first` the `/FirstChar`, `widths` the
/// `/Widths` array verbatim, `missing` the descriptor's `/MissingWidth`, and
/// `text` the hex string drawn at 20 pt from (20, 100).
fn missing_width_pdf(
    differences: &str,
    first: i32,
    widths: &str,
    missing: i32,
    text: &str,
) -> Vec<u8> {
    let mut pdf = Pdf::new();
    pdf.object(1, b"<< /Type /Catalog /Pages 2 0 R >>");
    pdf.object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] \
          /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    );
    pdf.stream(
        4,
        b"",
        format!("BT /F1 20 Tf 20 100 Td {text} Tj ET").as_bytes(),
    );
    pdf.object(
        5,
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /Encoding << /Type /Encoding /Differences [{differences}] >> \
             /FirstChar {first} /LastChar 66 /Widths [{widths}] \
             /FontDescriptor 6 0 R >>"
        )
        .as_bytes(),
    );
    pdf.object(
        6,
        format!(
            "<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 \
             /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 700 \
             /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth {missing} >>"
        )
        .as_bytes(),
    );
    pdf.finish()
}

fn render(pdf: Vec<u8>) -> RenderedPage {
    let document = Document::open(pdf).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, a] = rendered.canvas.pixel(x, y).expect("inside the canvas");
    assert_eq!(a, 255, "the canvas is opaque");
    [r, g, b]
}

/// Runs of inked columns in a band, left to right.
fn ink_runs(rendered: &RenderedPage, x0: u32, y0: u32, x1: u32, y1: u32) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for x in x0..x1 {
        let inked = (y0..y1).any(|y| pixel(rendered, x, y) != [255, 255, 255]);
        match (inked, runs.last_mut()) {
            (true, Some(last)) if last.1 == x => last.1 = x + 1,
            (true, _) => runs.push((x, x + 1)),
            (false, _) => {}
        }
    }
    runs
}

/// The distance between the starts of the two `A` glyphs, in device pixels.
/// The middle code paints no ink, so this is the first advance plus the second.
fn advance_between_glyphs(rendered: &RenderedPage) -> f64 {
    let runs = ink_runs(rendered, 0, 80, 300, 130);
    assert_eq!(runs.len(), 2, "two glyphs on the page: {runs:?}");
    f64::from(runs[1].0 - runs[0].0)
}

#[test]
fn missing_width_advances_a_code_above_the_widths_array() {
    // `/Widths` covers only code 65. The middle code 66 is above the array, so
    // it advances by `/MissingWidth` 900: at 20 pt the two `A`s are
    // 600/1000*20 + 900/1000*20 = 30 px apart. Ignoring `/MissingWidth` would
    // put them 12 px apart.
    let pdf = missing_width_pdf("65 /A 66 /space", 65, "600", 900, "<414241>");
    let rendered = render(pdf);
    let distance = advance_between_glyphs(&rendered);
    assert!(
        (distance - 30.0).abs() <= 1.5,
        "the code outside /Widths advanced {distance} px, expected 30"
    );
}

#[test]
fn missing_width_advances_a_code_below_first_char() {
    // `/FirstChar` is 66, so code 65 is below the array and takes
    // `/MissingWidth` 900 while code 66 takes its own 600. The order is
    // reversed from the test above: 600/1000*20 + 900/1000*20 = 30 px.
    let pdf = missing_width_pdf("65 /space 66 /A", 66, "600", 900, "<424142>");
    let rendered = render(pdf);
    let distance = advance_between_glyphs(&rendered);
    assert!(
        (distance - 30.0).abs() <= 1.5,
        "the code below /FirstChar advanced {distance} px, expected 30"
    );
}

#[test]
fn widths_inside_the_array_win_over_missing_width() {
    // Both codes are covered: 65 takes 600 and 66 takes 300, so the `A`s are
    // 600/1000*20 + 300/1000*20 = 18 px apart even though `/MissingWidth` is
    // 900. Using `/MissingWidth` for a covered code would give 30 px.
    let pdf = missing_width_pdf("65 /A 66 /space", 65, "600 300", 900, "<414241>");
    let rendered = render(pdf);
    let distance = advance_between_glyphs(&rendered);
    assert!(
        (distance - 18.0).abs() <= 1.5,
        "a code inside /Widths advanced {distance} px, expected 18"
    );
}
