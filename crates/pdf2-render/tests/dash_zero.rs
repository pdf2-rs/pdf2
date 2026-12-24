//! Zero-length entries in a dash pattern still occupy their alternation slot
//! (`8.4.3.6`): `[0 10]` paints nothing and `[5 0 5 10]` keeps 10-unit dashes.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn pdf_with_content(content: &str) -> Vec<u8> {
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>".to_vec(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content.as_bytes(),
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
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn render(content: &str) -> RenderedPage {
    let document = Document::open(pdf_with_content(content)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn painted(rendered: &RenderedPage, x: u32) -> bool {
    rendered.canvas.pixel(x, 50).expect("in bounds") != [255, 255, 255, 255]
}

#[test]
fn a_zero_length_on_entry_paints_nothing() {
    let rendered = render("2 w 10 50 m 90 50 l [0 10] 0 d S");
    for x in (10..90).step_by(5) {
        assert!(!painted(&rendered, x), "all-off dash painted at x={x}");
    }
}

#[test]
fn a_zero_length_off_entry_keeps_the_alternation() {
    // 5 on, 0 off, 5 on, 10 off: 10 painted, 10 empty, repeating.
    let rendered = render("2 w 10 50 m 90 50 l [5 0 5 10] 0 d S");
    for x in [25, 45, 65, 85] {
        assert!(!painted(&rendered, x), "gap at x={x}");
    }
    for x in [15, 35, 55, 75] {
        assert!(painted(&rendered, x), "dash at x={x}");
    }
}
