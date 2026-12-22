//! Nested soft masks must share one off-screen canvas budget per render.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number};

fn pdf_with_nested_soft_masks() -> Vec<u8> {
    let page = 2048u32;
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: Vec<(usize, usize)> = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    let resources = b"/ExtGState << /GS1 5 0 R /GS2 6 0 R /GS3 7 0 R /GS4 8 0 R /GS5 9 0 R >>";
    let mut rbody = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page} {page}] /Contents 4 0 R /Resources << "
    )
    .into_bytes();
    rbody.extend_from_slice(resources);
    rbody.extend_from_slice(b" >> >>");
    object(3, &rbody, &mut out);
    let content = b"/GS1 gs";
    let mut body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    body.extend_from_slice(content);
    body.extend_from_slice(b"\nendstream");
    object(4, &body, &mut out);
    for level in 1..=5usize {
        let form = 9 + level;
        let dict = format!("<< /Type /ExtGState /SMask << /S /Luminosity /G {form} 0 R >> >>");
        object(4 + level, dict.as_bytes(), &mut out);
    }
    for level in 1..=5usize {
        let content: &[u8] = if level < 5 {
            match level {
                1 => b"/GS2 gs",
                2 => b"/GS3 gs",
                3 => b"/GS4 gs",
                _ => b"/GS5 gs",
            }
        } else {
            b""
        };
        let mut body = format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length {} >>\nstream\n",
            content.len()
        )
        .into_bytes();
        body.extend_from_slice(content);
        body.extend_from_slice(b"\nendstream");
        object(9 + level, &body, &mut out);
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for (_, offset) in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn nested_soft_masks_share_an_offscreen_budget() {
    // Each 2048×2048 mask backdrop is 16 MiB; five nested masks demand 80 MiB
    // over the 64 MiB off-screen budget, so the fifth is reported rather than
    // allocating another canvas.
    let document = Document::open(pdf_with_nested_soft_masks()).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        rendered.report.to_string().contains("gs"),
        "over-budget nested mask reported: {}",
        rendered.report
    );
    assert_eq!(
        (rendered.canvas.width(), rendered.canvas.height()),
        (2048, 2048)
    );
}
