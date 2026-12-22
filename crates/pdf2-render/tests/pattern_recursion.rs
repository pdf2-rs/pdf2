//! Self-referential tiling patterns must not multiply work across the nesting
//! cap: a cell that fills with its own pattern branches 4 ways per level.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number};

fn pdf_with_recursive_pattern() -> Vec<u8> {
    let content = b"/Pattern cs /P scn 0 0 10 10 re f";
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
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R /Resources << /Pattern << /P 5 0 R >> >> >>",
        &mut out,
    );
    let mut body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    body.extend_from_slice(content);
    body.extend_from_slice(b"\nendstream");
    object(4, &body, &mut out);
    let pattern = format!(
        "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] /XStep 1 /YStep 1 /Resources << /Pattern << /P 5 0 R >> >> /Length {} >>\nstream\n",
        content.len()
    );
    let mut body = pattern.into_bytes();
    body.extend_from_slice(content);
    body.extend_from_slice(b"\nendstream");
    object(5, &body, &mut out);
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
fn a_recursive_tiling_pattern_is_bounded() {
    let document = Document::open(pdf_with_recursive_pattern()).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        rendered.report.to_string().contains("pattern"),
        "nested pattern work is capped and reported: {}",
        rendered.report
    );
}
