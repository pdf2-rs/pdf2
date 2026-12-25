//! Shared Type0 documents for predefined CMap integration tests.

use pdf2::Document;

/// Assemble a classic-xref PDF around raw `(number, body)` byte pairs.
///
/// The content stream carries high bytes (CP949/Big5), which are not valid
/// UTF-8, so the bodies are `&[u8]` rather than `&str`.
fn pdf(objects: &[(u32, &[u8])]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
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
    out
}

/// A one-page Type0 document: a CID font with `/Encoding <encoding>`, no
/// `/ToUnicode`, and a content stream that shows `codes` (hex) as text.
///
/// `ordering` is the `/CIDSystemInfo` `/Ordering` string the descendant declares.
pub(crate) fn type0_with(encoding: &str, ordering: &str, codes_hex: &str) -> Vec<u8> {
    let content = format!("BT /F1 12 Tf 10 50 Td <{codes_hex}> Tj ET");
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    pdf(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>"),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, stream.as_bytes()),
        (
            5,
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /{encoding} \
                 /DescendantFonts [6 0 R] >>"
            )
            .as_bytes(),
        ),
        (
            6,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering ({ordering}) /Supplement 0 >> \
                 /DW 1000 >>"
            )
            .as_bytes(),
        ),
    ])
}

pub(crate) fn extract(bytes: &[u8]) -> String {
    let document = Document::open(bytes).expect("document opens");
    let page = document.page(0).expect("page");
    document.extract_text(&page).expect("text")
}
