use super::Function;
use pdf2::{Document, Object};

/// A PDF holding the given objects (number, body bytes).
pub(super) fn document(objects: &[(u32, Vec<u8>)]) -> Document {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: Vec<(u32, usize)> = Vec::new();
    for (number, body) in objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 1\n0000000000 65535 f \n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    Document::open(out).expect("document")
}

pub(super) fn parse(objects: &[(u32, Vec<u8>)], number: u32) -> Function {
    let document = document(objects);
    Function::parse(
        &document,
        &Object::Reference(pdf2::ObjectId::new(number, 0)),
    )
    .expect("parse")
}

pub(super) fn stream(number: u32, dict: &str, body: &[u8]) -> (u32, Vec<u8>) {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out.extend_from_slice(b"\nendstream");
    (number, out)
}

pub(super) fn object(number: u32, body: &str) -> (u32, Vec<u8>) {
    (number, body.as_bytes().to_vec())
}
