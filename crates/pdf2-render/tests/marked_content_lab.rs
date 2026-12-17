//! Marked-content robustness and CIE Lab colour, both observed in documents
//! that other viewers render but the rasteriser used to blank or paint black.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn pdf(content: &str, extra_objects: &[&str], page_extra: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R{page_extra} >>"
    );
    object(3, page.as_bytes(), &mut out);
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
    for (index, body) in extra_objects.iter().enumerate() {
        object(5 + index, body.as_bytes(), &mut out);
    }
    let xref = out.len();
    let size = 5 + extra_objects.len();
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for number in 1..size {
        match offsets.iter().find(|(n, _)| *n == number) {
            Some((_, offset)) => {
                out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes())
            }
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, a] = rendered.canvas.pixel(x, y).expect("in bounds");
    assert_eq!(a, 255);
    [r, g, b]
}

#[test]
fn unclosed_artifact_bmc_markers_do_not_swallow_the_page() {
    // A scanned form begins with repeated `/Artifact BMC` and never closes
    // them. The old pre-scan looked for a matching EMC, reached EOF, and painted
    // nothing. The markers are no-ops; the fill after them must paint.
    let content = "/Artifact BMC\n/Artifact BMC\n/Artifact BMC\n0 0 1 rg 10 50 50 40 re f\n";
    let rendered = render(pdf(content, &[], ""));
    assert_eq!(pixel(&rendered, 20, 20), [0, 0, 255]);
    assert_eq!(rendered.report.to_string(), "all operators supported");
}

#[test]
fn hidden_optional_content_is_skipped_to_its_emc() {
    // Catalog /OCProperties hides OCG 7; the red square is inside a `/OC 7 0 R`
    // sequence and the green square after its EMC must still draw.
    let content = "1 0 0 rg /P << /OC 7 0 R >> BDC 10 50 40 40 re f EMC 0 1 0 rg 60 50 40 40 re f";
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [7 0 R] /D << /OFF [7 0 R] >> >> >>",
        &mut out,
    );
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &mut out,
    );
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .as_bytes(),
        &mut out,
    );
    object(7, b"<< /Type /OCG /Name (Hidden) >>", &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 8\n0000000000 65535 f \n");
    for number in 1..8 {
        match offsets.iter().find(|(n, _)| *n == number) {
            Some((_, offset)) => {
                out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes())
            }
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    let rendered = render(out);
    assert_eq!(
        pixel(&rendered, 20, 20),
        [255, 255, 255],
        "hidden red square"
    );
    assert_eq!(
        pixel(&rendered, 70, 20),
        [0, 255, 0],
        "green square after EMC"
    );
}

#[test]
fn lab_colour_space_paints_white_and_black() {
    let extra = "[/Lab << /WhitePoint [0.9642 1 0.8249] /Range [-128 127 -128 127] >>]";
    let page = " /Resources << /ColorSpace << /CS0 5 0 R >> >>";
    let content = "0 0 1 rg 0 0 100 100 re f\n/CS0 cs 100 0 0 sc 10 50 35 35 re f\n/CS0 cs 0 0 0 sc 55 50 35 35 re f";
    let rendered = render(pdf(content, &[extra], page));
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    let white = pixel(&rendered, 25, 25);
    assert!(
        white.iter().all(|&c| c >= 250),
        "Lab 100,0,0 is white: {white:?}"
    );
    assert_eq!(pixel(&rendered, 70, 25), [0, 0, 0], "Lab 0,0,0 is black");
}
