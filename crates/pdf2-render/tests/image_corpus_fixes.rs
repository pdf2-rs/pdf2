//! Image paths found by rendering a real-world documents corpus:
//! packed 2/4-bit samples, Indexed `/Decode [0 255]`, soft masks behind a
//! non-Flate filter chain, rotated image targets, and `/ImageMask` stencils.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

struct Pdf {
    out: Vec<u8>,
    offsets: Vec<(usize, usize)>,
}

impl Pdf {
    fn new() -> Self {
        Self {
            out: b"%PDF-2.0\n".to_vec(),
            offsets: Vec::new(),
        }
    }

    fn obj(&mut self, number: usize, body: &[u8]) -> &mut Self {
        self.offsets.push((number, self.out.len()));
        self.out
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.out.extend_from_slice(body);
        self.out.extend_from_slice(b"\nendobj\n");
        self
    }

    fn stream(&mut self, number: usize, entries: &str, data: &[u8]) -> &mut Self {
        self.offsets.push((number, self.out.len()));
        self.out
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.out.extend_from_slice(
            format!("<< /Length {} {entries} >>\nstream\n", data.len()).as_bytes(),
        );
        self.out.extend_from_slice(data);
        self.out.extend_from_slice(b"\nendstream\nendobj\n");
        self
    }

    fn finish(mut self) -> Vec<u8> {
        let xref = self.out.len();
        let size = self.offsets.iter().map(|(n, _)| *n).max().unwrap_or(0) + 1;
        self.out
            .extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for number in 1..size {
            let offset = self
                .offsets
                .iter()
                .find(|(n, _)| *n == number)
                .map(|(_, offset)| *offset)
                .unwrap_or(0);
            let kind = if offset == 0 { b'f' } else { b'n' };
            self.out
                .extend_from_slice(format!("{offset:010} 00000 {kind} \n").as_bytes());
        }
        self.out.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        self.out
    }
}

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open fixture");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, a] = rendered.canvas.pixel(x, y).expect("in bounds");
    assert_eq!(a, 255);
    [r, g, b]
}

fn page_with_image(
    width: f64,
    height: f64,
    content: &str,
    image_entries: &str,
    image_data: &[u8],
) -> Vec<u8> {
    let mut pdf = Pdf::new();
    pdf.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Contents 4 0 R \
         /Resources << /XObject << /Im0 5 0 R >> >> >>"
    );
    pdf.obj(3, page.as_bytes());
    pdf.stream(4, "", content.as_bytes());
    pdf.stream(5, image_entries, image_data);
    pdf.finish()
}

#[test]
fn two_and_four_bit_samples_are_unpacked_and_scaled() {
    let two = render(page_with_image(
        4.0,
        1.0,
        "q 4 0 0 1 0 0 cm /Im0 Do Q",
        "/Type /XObject /Subtype /Image /Width 4 /Height 1 /ColorSpace /DeviceGray \
         /BitsPerComponent 2",
        &[0b00_01_10_11],
    ));
    let values: Vec<u8> = (0..4).map(|x| pixel(&two, x, 0)[0]).collect();
    assert_eq!(values, [0, 85, 170, 255]);

    let four = render(page_with_image(
        2.0,
        1.0,
        "q 2 0 0 1 0 0 cm /Im0 Do Q",
        "/Type /XObject /Subtype /Image /Width 2 /Height 1 /ColorSpace /DeviceGray \
         /BitsPerComponent 4",
        &[0x0F],
    ));
    assert_eq!(pixel(&four, 0, 0), [0, 0, 0]);
    assert_eq!(pixel(&four, 1, 0), [255, 255, 255]);
}

#[test]
fn indexed_decode_255_selects_all_palette_entries() {
    let pdf = page_with_image(
        4.0,
        1.0,
        "q 4 0 0 1 0 0 cm /Im0 Do Q",
        "/Type /XObject /Subtype /Image /Width 4 /Height 1 \
         /ColorSpace [/Indexed /DeviceRGB 3 <FF000000FF000000FFFFFFFF>] \
         /BitsPerComponent 8 /Decode [0 255]",
        &[0, 1, 2, 3],
    );
    let rendered = render(pdf);
    assert_eq!(pixel(&rendered, 0, 0), [255, 0, 0]);
    assert_eq!(pixel(&rendered, 1, 0), [0, 255, 0]);
    assert_eq!(pixel(&rendered, 2, 0), [0, 0, 255]);
    assert_eq!(pixel(&rendered, 3, 0), [255, 255, 255]);
}

#[test]
fn indexed_image_samples_above_hival_clamp_to_the_last_entry() {
    // 8.6.6.3: hival 1 means a sample index outside 0..=1 is adjusted to the
    // nearest valid value, not left to miss the two-entry table.
    let pdf = page_with_image(
        4.0,
        1.0,
        "q 4 0 0 1 0 0 cm /Im0 Do Q",
        "/Type /XObject /Subtype /Image /Width 4 /Height 1 \
         /ColorSpace [/Indexed /DeviceRGB 1 <FF000000FF00>] \
         /BitsPerComponent 8",
        &[0, 1, 2, 255],
    );
    let rendered = render(pdf);
    assert_eq!(pixel(&rendered, 0, 0), [255, 0, 0]);
    assert_eq!(pixel(&rendered, 1, 0), [0, 255, 0]);
    assert_eq!(pixel(&rendered, 2, 0), [0, 255, 0]);
    assert_eq!(pixel(&rendered, 3, 0), [0, 255, 0]);
}

#[test]
fn a_soft_mask_with_a_non_flate_filter_chain_survives_downscaling() {
    // The colour image and its /SMask are ASCIIHexDecode streams rather than a
    // single Flate stream. The downscaler used to treat the whole decoded raster
    // as one source row; only row 0 had a mask, so the rest of the page vanished.
    let mut pdf = Pdf::new();
    pdf.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 1] /Contents 4 0 R \
          /Resources << /XObject << /Im0 5 0 R >> >> >>",
    );
    pdf.stream(4, "", b"q 2 0 0 1 0 0 cm /Im0 Do Q");
    let mut rgb_hex = String::new();
    for _ in 0..(8 * 4) {
        rgb_hex.push_str("FF0000");
    }
    rgb_hex.push('>');
    let mut mask_hex = String::new();
    for _ in 0..(8 * 4) {
        mask_hex.push_str("FF");
    }
    mask_hex.push('>');
    pdf.stream(
        5,
        "/Type /XObject /Subtype /Image /Width 8 /Height 4 /ColorSpace /DeviceRGB \
         /BitsPerComponent 8 /Filter /ASCIIHexDecode /SMask 6 0 R",
        rgb_hex.as_bytes(),
    );
    pdf.stream(
        6,
        "/Type /XObject /Subtype /Image /Width 8 /Height 4 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Filter [/ASCIIHexDecode]",
        mask_hex.as_bytes(),
    );
    let rendered = render(pdf.finish());
    assert_eq!(pixel(&rendered, 0, 0), [255, 0, 0]);
    assert_eq!(pixel(&rendered, 1, 0), [255, 0, 0]);
}

#[test]
fn a_rotated_image_keeps_all_rows_after_target_capping() {
    // Native 4×2, drawn rotated with a 2×4 bounding box. The old target used the
    // bounding box (2×4) and upsampled source height 2 to 4, leaving empty target
    // rows that painted black; the CTM basis vectors give (4, 2) and no downscale.
    let data = [255_u8, 0, 0].repeat(4 * 2);
    let pdf = page_with_image(
        10.0,
        10.0,
        "q 0 -4 2 0 5 6 cm /Im0 Do Q",
        "/Type /XObject /Subtype /Image /Width 4 /Height 2 /ColorSpace /DeviceRGB \
         /BitsPerComponent 8",
        &data,
    );
    let rendered = render(pdf);
    for y in 5..=7 {
        assert_eq!(pixel(&rendered, 6, y), [255, 0, 0], "middle row {y}");
    }
}

#[test]
fn an_image_mask_paints_the_current_fill_colour() {
    let mut pdf = Pdf::new();
    pdf.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 1] /Contents 4 0 R \
          /Resources << /XObject << /Im0 5 0 R >> >> >>",
    );
    pdf.stream(
        4,
        "",
        b"1 0 0 rg 0 0 2 1 re f 0 0 1 rg 2 0 0 1 0 0 cm /Im0 Do Q",
    );
    pdf.stream(
        5,
        "/Type /XObject /Subtype /Image /Width 2 /Height 1 /ImageMask true \
         /BitsPerComponent 1",
        &[0b10_000000],
    );
    let rendered = render(pdf.finish());
    assert_eq!(pixel(&rendered, 0, 0), [255, 0, 0], "bit 1 is transparent");
    assert_eq!(
        pixel(&rendered, 1, 0),
        [0, 0, 255],
        "bit 0 paints current fill"
    );
}
