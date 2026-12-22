//! Oversized marked-content property arrays are refused before resolution.

use pdf2::{Document, Error};

fn page_with(resources: &str, content: &str) -> Vec<u8> {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let objects = [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_owned()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned()),
        (
            3,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
                 /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> {resources} >> >>"
            ),
        ),
        (4, body),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in &objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn oversized_array() -> String {
    let mut text = String::from("[");
    for index in 0..4097 {
        if index > 0 {
            text.push(' ');
        }
        text.push('0');
    }
    text.push(']');
    text
}

fn assert_refused(resources: &str, content: &str) {
    let bytes = page_with(resources, content);
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("oversized property array must be refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a marked-content property array",
                limit: 4096
            }
        ),
        "{error}"
    );
}

#[test]
fn oversized_properties_resource_array_is_refused() {
    let array = oversized_array();
    assert_refused(
        &format!("/Properties {array}"),
        "BT /F1 12 Tf 10 50 Td /Span /MC0 BDC (X) Tj EMC ET",
    );
}

#[test]
fn oversized_named_property_value_array_is_refused() {
    let array = oversized_array();
    assert_refused(
        &format!("/Properties << /MC0 {array} >>"),
        "BT /F1 12 Tf 10 50 Td /Span /MC0 BDC (X) Tj EMC ET",
    );
}

#[test]
fn oversized_actual_text_array_is_refused() {
    let array = oversized_array();
    assert_refused(
        &format!("/Properties << /MC0 << /ActualText {array} >> >>"),
        "BT /F1 12 Tf 10 50 Td /Span /MC0 BDC (X) Tj EMC ET",
    );
}
