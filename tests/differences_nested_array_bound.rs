//! Font `/Encoding /Differences` nested direct arrays are refused without
//! resolving the objects they reference.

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

fn document_with_differences(differences: &str) -> Document {
    let content = "BT /F1 12 Tf 10 50 Td (A) Tj ET";
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .into(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /Encoding << /Differences [{differences}] >> >>"
        ),
    ]);
    Document::open(bytes).expect("opens")
}

fn assert_malformed_differences(document: &Document) {
    let page = document.page(0).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("nested /Differences array must be refused");
    assert!(
        matches!(
            error,
            Error::Malformed {
                what: "/Differences entries must be integers or names",
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn nested_differences_array_does_not_resolve_missing_references() {
    // 99 0 R does not exist: resolving the nested direct array fails with a
    // missing-object error instead of classifying the nested array by shape.
    let document = document_with_differences("0 /A [99 0 R]");
    assert_malformed_differences(&document);
}

#[test]
fn nested_differences_array_does_not_resolve_repeated_references() {
    let entries = format!("0 /A [{}]", "99 0 R ".repeat(4096));
    let document = document_with_differences(&entries);
    assert_malformed_differences(&document);
}
