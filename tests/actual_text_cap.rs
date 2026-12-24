//! Marked-content `/ActualText` strings are capped like other PDF text reads.

use pdf2::{Document, Error};

fn page_with(content: &str) -> Vec<u8> {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let objects = [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_owned()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
             /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_owned(),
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

fn assert_refused(actual_text: &str) {
    let content =
        format!("BT /F1 12 Tf 10 50 Td /Span << /ActualText <{actual_text}> >> BDC (X) Tj EMC ET");
    let bytes = page_with(&content);
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("oversized /ActualText must be refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a text string",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn oversized_actual_text_string_is_refused() {
    // A 4097-byte single-byte string: encoded size is under the pre-decode
    // ceiling, the decoded length is over MAX_TEXT_BYTES.
    assert_refused(&"41".repeat(4097));
}

#[test]
fn oversized_actual_text_utf16_is_refused_before_decoding() {
    // 2 + 2 * 4499 = 9000 encoded bytes, above the pre-decode ceiling.
    let mut hex = String::from("FEFF");
    hex.push_str(&"0041".repeat(4499));
    assert_refused(&hex);
}
