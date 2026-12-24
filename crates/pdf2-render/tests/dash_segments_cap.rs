//! A dash pattern is amplified by a long path into one run per dash piece;
//! one stroke may not generate an unbounded number of dash segments.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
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
fn a_dash_pattern_that_would_emit_too_many_segments_is_refused() {
    // A 70-point line with a 0.001/0.001 pattern crosses 70 000 dash pieces.
    let content = "[0.001 0.001] 0 d 0 5 m 70 5 l S";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>".to_owned(),
        stream,
    ]);
    let document = Document::open(bytes).expect("opens");
    let error = render_page_number(&document, 0, &RenderOptions::default())
        .expect_err("dash pieces past the segment cap must be refused");
    assert!(
        matches!(
            error,
            pdf2::Error::TooMany {
                what: "dash segments",
                limit: 65_536
            }
        ),
        "{error:?}"
    );
}
