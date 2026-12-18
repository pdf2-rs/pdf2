use pdf2::Document;
use pdf2_render::{Error, RenderOptions, render_page_number};

fn pdf_with_content(content: &[u8]) -> Vec<u8> {
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R >>".to_vec(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content,
            b"\nendstream",
        ]
        .concat(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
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

#[test]
fn a_deep_operand_stack_is_refused() {
    let content = "1 ".repeat(4097);
    let document = Document::open(pdf_with_content(content.as_bytes())).expect("open");
    let error = render_page_number(&document, 0, &RenderOptions::default())
        .expect_err("deep operand stack refused");
    assert!(
        matches!(error, Error::TooMany { what, limit } if what.contains("content operands") && limit == 4096),
        "operand ceiling: {error:?}"
    );
}

#[test]
fn a_deep_saved_state_stack_is_refused() {
    let content = "q ".repeat(257);
    let document = Document::open(pdf_with_content(content.as_bytes())).expect("open");
    let error = render_page_number(&document, 0, &RenderOptions::default())
        .expect_err("deep q stack refused");
    assert!(
        matches!(error, Error::TooMany { what, limit } if what.contains("saved graphics states") && limit == 256),
        "state ceiling: {error:?}"
    );
}
