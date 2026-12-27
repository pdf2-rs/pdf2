//! A finite but huge squiggly quad must not overflow the segment count.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number};

fn pdf() -> Vec<u8> {
    let content = b"";
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots [5 0 R] >>".to_vec(),
        {
            let mut body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            body.extend_from_slice(content);
            body.extend_from_slice(b"\nendstream");
            body
        },
        b"<< /Type /Annot /Subtype /Squiggly /Rect [5 5 15 15] /QuadPoints [100000000000000000000 100000000000000000000 200000000000000000000 100000000000000000000 100000000000000000000 0 200000000000000000000 0] /C [1 0 0] >>".to_vec(),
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
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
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

#[test]
fn huge_finite_squiggly_quad_renders_without_overflow() {
    let document = Document::open(pdf()).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        !rendered.report.to_string().contains("unsupported"),
        "the huge but finite quad must not panic or report an unsupported operator: {}",
        rendered.report
    );
}
