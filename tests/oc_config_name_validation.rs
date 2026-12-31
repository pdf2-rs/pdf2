//! An optional-content configuration `/Name` is non-empty and bounded on its
//! encoded and decoded bytes, matching what the authoring API accepts.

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

fn document_with_config(entry: &str) -> pdf2::Result<Document> {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_string(),
        "<< /OCGs [5 0 R] /Configs [6 0 R] >>".to_string(),
        "<< /Type /OCG /Name (Group) >>".to_string(),
        format!("<< /Name {entry} /BaseState /ON >>"),
    ]))
}

#[test]
fn empty_configuration_name_is_refused() {
    let document = document_with_config("()").expect("opens");
    let error = document
        .optional_content_configurations()
        .expect_err("an empty configuration name must be refused");
    assert!(
        matches!(error, Error::Malformed { .. }),
        "unexpected error: {error:?}"
    );
}

#[test]
fn overlong_configuration_name_is_refused() {
    let too_long = format!("({})", "A".repeat(4097));
    let document = document_with_config(&too_long).expect("opens");
    let error = document
        .optional_content_configurations()
        .expect_err("a 4097-byte configuration name must be refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "an optional content configuration name",
                limit: 4096
            }
        ),
        "unexpected error: {error:?}"
    );

    // The encoded-byte bound rejects a UTF-16BE name before it is decoded:
    // 4097 characters encode to 8196 bytes, past the 8194-byte encoded cap.
    let mut utf16 = vec![0xFE, 0xFF];
    for _ in 0..4097 {
        utf16.extend_from_slice(&[0x00, b'A']);
    }
    let hex: String = utf16.iter().map(|byte| format!("{byte:02X}")).collect();
    let document = document_with_config(&format!("<{hex}>")).expect("opens");
    let error = document
        .optional_content_configurations()
        .expect_err("an overlong encoded name must be refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "an optional content configuration name",
                limit: 4096
            }
        ),
        "unexpected error: {error:?}"
    );
}

#[test]
fn valid_configuration_name_is_read() {
    let document = document_with_config("(View)").expect("opens");
    let configs = document
        .optional_content_configurations()
        .expect("configuration reads");
    assert_eq!(configs.len(), 1);
    assert_eq!(configs[0].name, "View");
}
