//! WinAnsiEncoding repeats `space` at 0xA0 and `hyphen` at 0xAD
//! (ISO 32000-2 Annex D.2, Table D.2 note 5).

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
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
              /Encoding /WinAnsiEncoding >>"
                .to_vec(),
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
fn win_ansi_maps_repeated_space_and_hyphen_codes() {
    // 0xA0 before 0xAD and "A": space should separate the searchable words,
    // and 0xAD should extract as an ASCII hyphen rather than soft hyphen.
    let doc = document(b"BT /F1 12 Tf 10 700 Td <41A042AD> Tj ET");
    let page = doc.page(0).expect("page");
    let text = doc.extract_text(&page).expect("text");
    assert_eq!(text, "A B-");
    assert!(text.is_ascii(), "both codes are ASCII space and hyphen");
    assert_eq!(
        doc.search_matches("B-").expect("matches").len(),
        1,
        "hyphen is searchable as ASCII"
    );
}
