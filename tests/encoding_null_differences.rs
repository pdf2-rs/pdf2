//! A null `/Differences` dictionary entry is equivalent to an absent one
//! (ISO 32000-2 7.3.9), so the font keeps its `/BaseEncoding`.

use pdf2::Document;

fn document(font_encoding: &str, extra: Option<(u32, &str)>) -> Document {
    let content = b"BT /F1 12 Tf 10 700 Td (Hello) Tj ET";
    let mut objects: Vec<(u32, Vec<u8>)> = vec![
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
                content.as_slice(),
                b"\nendstream",
            ]
            .concat(),
        ),
        (
            5,
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding {font_encoding} >>"
            )
            .into_bytes(),
        ),
    ];
    if let Some((number, body)) = extra {
        objects.push((number, body.as_bytes().to_vec()));
    }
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
fn null_differences_keep_the_base_encoding() {
    let direct = document(
        "<< /BaseEncoding /WinAnsiEncoding /Differences null >>",
        None,
    );
    let page = direct.page(0).expect("page");
    assert_eq!(
        direct.extract_text(&page).expect("text"),
        "Hello",
        "a direct null /Differences is absent"
    );

    let indirect = document(
        "<< /BaseEncoding /WinAnsiEncoding /Differences 9 0 R >>",
        Some((9, "null")),
    );
    let page = indirect.page(0).expect("page");
    assert_eq!(
        indirect.extract_text(&page).expect("text"),
        "Hello",
        "an indirect null /Differences is absent"
    );
}
