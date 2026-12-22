//! A named destination that aliases itself, directly or through references,
//! is refused instead of recursing until the stack overflows.

use pdf2::{Document, Error};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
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
fn a_string_destination_aliasing_itself_is_refused() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /A (A) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ]);
    let document = Document::open(bytes).expect("opens");
    let error = document
        .named_destination("A")
        .expect_err("a self-aliasing string destination is a cycle");
    assert!(matches!(error, Error::Malformed { .. }), "{error}");
}

#[test]
fn a_reference_destination_cycle_is_refused() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /A 4 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "5 0 R",
        "4 0 R",
    ]);
    let document = Document::open(bytes).expect("opens");
    let error = document
        .named_destination("A")
        .expect_err("a reference cycle is a cycle");
    assert!(matches!(error, Error::Malformed { .. }), "{error}");
}
