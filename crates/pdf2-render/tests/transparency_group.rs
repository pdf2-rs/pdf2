//! Transparency groups (11.6.6): `BDC`/`BMC` … `EMC` draws its body into an
//! offscreen buffer that keeps its own alpha, then composites it onto the page.
//!
//! The proof is that a group whose `/ca` fades it lands between the page and the
//! group's own colour, where drawing the body directly would land on the colour.
//! A red group at `/ca 0.5` over a white page is pink, not red.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

/// A one-page PDF: a white page, then a transparency group drawing a red square
/// at group alpha `ca`. The group body is `x y w h re f` in red.
fn pdf(ca: Option<&str>, group: bool) -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &mut out,
    );
    // The content: a white background, then either a transparency group or the
    // same square drawn directly.
    let mut content = String::from("1 1 1 rg 0 0 100 100 re f\n");
    if group {
        content.push_str("q\n");
        // Operands precede the operator: the property list, then BDC.
        content.push_str("<< /Group << /Type /Transparency");
        if let Some(ca) = ca {
            content.push_str(" /CA ");
            content.push_str(ca);
            content.push_str(" /ca ");
            content.push_str(ca);
        }
        content.push_str(" >> >> BDC\n");
        content.push_str("1 0 0 rg 20 20 60 60 re f\n");
        content.push_str("EMC\n");
        content.push_str("Q\n");
    } else {
        content.push_str("1 0 0 rg 20 20 60 60 re f\n");
    }
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        )
        .as_bytes(),
        &mut out,
    );
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for number in 1..5_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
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
fn a_group_draws_its_body_onto_the_page() {
    // A group at full alpha draws its red square onto the white page: the centre
    // is red, the corner outside the square is white. This is the baseline — the
    // group must not lose or double its content.
    let rendered = render(pdf(Some("1"), true));
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the group draws: {}",
        rendered.report
    );
    // Centre of the square (50, 50 in PDF y-up; canvas y is top-down, so 50 from
    // the top is the middle).
    assert_eq!(
        pixel(&rendered, 50, 50),
        [255, 0, 0, 255],
        "the square is red"
    );
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "outside the square is the white page"
    );
}

#[test]
fn a_group_ca_fades_the_whole_group_onto_the_page() {
    // A group at `/ca 0.5` composites its red square at half coverage: the centre
    // is red over white at 50%, i.e. pink (128, 128, 128 is grey; red at 50% over
    // white is (255, 128, 128)). Drawing the square directly would be pure red.
    let rendered = render(pdf(Some("0.5"), true));
    let centre = pixel(&rendered, 50, 50);
    assert_eq!(
        centre,
        [255, 128, 128, 255],
        "a /ca 0.5 group fades red toward white: {centre:?}"
    );
    // The corner outside the square is untouched by the group.
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "outside the square is the white page"
    );
}

#[test]
fn a_group_without_ca_draws_at_full_coverage() {
    // A group with no `/ca` draws its body at full coverage: the centre is red,
    // exactly as drawing it directly would be.
    let rendered = render(pdf(None, true));
    assert_eq!(
        pixel(&rendered, 50, 50),
        [255, 0, 0, 255],
        "a group without /ca is fully opaque"
    );
}
