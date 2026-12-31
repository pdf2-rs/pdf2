//! `/OCProperties /D /AS` selects a configuration by name, never by string.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn document_with_default(extra: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /OCProperties << /D << /Name (Default) /BaseState /ON {extra} >> >> >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

#[test]
fn as_name_is_returned() {
    let document = document_with_default("/AS /View1");
    assert_eq!(
        document
            .optional_content_selected_configuration()
            .expect("reads /AS"),
        Some("View1".into())
    );
}

#[test]
fn as_string_is_refused() {
    let document = document_with_default("/AS (View1)");
    let error = document
        .optional_content_selected_configuration()
        .expect_err("a string /AS is malformed");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn absent_as_yields_none_and_null_as_is_refused() {
    let document = document_with_default("");
    assert_eq!(
        document
            .optional_content_selected_configuration()
            .expect("absent /AS"),
        None
    );
    let document = document_with_default("/AS null");
    let error = document
        .optional_content_selected_configuration()
        .expect_err("null /AS is not a name");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}
