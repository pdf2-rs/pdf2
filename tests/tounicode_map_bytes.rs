//! A `/ToUnicode` bfrange can map a tiny CMap to millions of bytes of text:
//! one long destination is repeated for every code in the range. The total
//! mapped text must be bounded before the range is expanded.

use pdf2::{Document, Error};

fn pdf(objects: &[(u32, &str)]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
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

fn composite_with(to_unicode: &str, content: &str) -> Vec<u8> {
    let stream = |body: &str| format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len());
    let map = stream(to_unicode);
    let page = stream(content);
    pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, &page),
        (
            5,
            "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H \
             /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>",
        ),
        (
            6,
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /DW 1000 >>",
        ),
        (7, &map),
    ])
}

#[test]
fn a_bfrange_expanding_to_large_mapped_text_is_refused() {
    // 65 536 codes × 512 bytes of destination text = 32 MiB of mapped text
    // from a two-kilobyte destination. Before the cap this was expanded in
    // full (and a 1 Mi-code range with the same destination is a gigabyte).
    let destination = "0041".repeat(512);
    let map = format!(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n\
         1 beginbfrange\n\
         <0000> <FFFF> <{destination}>\n\
         endbfrange\n\
         endcmap\nend\nend\n"
    );
    let bytes = composite_with(&map, "BT /F1 12 Tf 10 50 Td <0000> Tj ET");
    let document = Document::open(bytes).expect("open");
    let page = document.page(0).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("over-budget mapped text is refused");
    assert!(matches!(error, Error::TooMany { .. }), "{error}");
}
