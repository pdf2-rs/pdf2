//! StandardEncoding's upper half (ISO 32000-2 Annex D.2, Table D.2).
//!
//! A simple font without `/Encoding` uses StandardEncoding, whose upper half
//! places punctuation, ligatures and accented letters at non-Latin-1 codes.

use pdf2::Document;

fn document(content: &[u8]) -> Document {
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
                content,
                b"\nendstream",
            ]
            .concat(),
        ),
        (
            5,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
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
fn standard_encoding_maps_the_upper_half_glyphs() {
    // 0xAE fi, 0xB7 bullet, 0xA9 quotesingle, 0xF1 ae.
    let doc = document(b"BT /F1 12 Tf 10 700 Td <AE B7 A9 F1> Tj ET");
    let page = doc.page(0).expect("page");
    assert_eq!(
        doc.extract_text(&page).expect("text"),
        "\u{FB01}\u{2022}'\u{00E6}"
    );
}
