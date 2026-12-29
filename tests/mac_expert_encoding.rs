//! `MacExpertEncoding` (ISO 32000-2 Annex D.4) in simple-font extraction,
//! including `/BaseEncoding` and `/Differences` overrides.

use pdf2::Document;

fn document(encoding: &str, content: &str) -> Document {
    let objects: Vec<(u32, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /MediaBox [0 0 612 792] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (
            4,
            [
                format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
                content.as_bytes(),
                b"\nendstream",
            ]
            .concat(),
        ),
        (
            5,
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
                 /Encoding {encoding} >>"
            )
            .into_bytes(),
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in &objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    Document::open(out).expect("document opens")
}

#[test]
fn mac_expert_encoding_decodes_annex_d4_codes_without_tounicode() {
    // 0x2C comma, 0x2D hyphen, 0x2E period, 0x3A colon, 0x3B semicolon,
    // 0x47 onequarter, 0x57 fi, 0x61 Asmall, 0x5B parenleftinferior.
    let doc = document(
        "/MacExpertEncoding",
        "BT /F1 12 Tf 10 700 Td (\\054\\055\\056\\072\\073\\107\\127\\141\\133) Tj ET",
    );
    let page = doc.page(0).expect("page");
    assert_eq!(
        doc.extract_text(&page).expect("text"),
        ",-.:;\u{00BC}\u{FB01}\u{F761}\u{208D}"
    );
}

#[test]
fn mac_expert_differences_override_the_base_encoding() {
    // 0x2C -> A, 0x57 -> bullet, 0x58 -> exclamsmall; 0x59 is still ffi.
    let doc = document(
        "<< /BaseEncoding /MacExpertEncoding \
         /Differences [44 /A 87 /bullet 88 /exclamsmall] >>",
        "BT /F1 12 Tf 10 700 Td (\\054\\127\\130\\131) Tj ET",
    );
    let page = doc.page(0).expect("page");
    assert_eq!(
        doc.extract_text(&page).expect("text"),
        "A\u{2022}\u{F721}\u{FB03}"
    );
}
