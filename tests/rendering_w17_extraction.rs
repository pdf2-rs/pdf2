//! Wave-17 extraction conformance: text inside Form XObjects (`8.10`) and the
//! full set of Adobe ligature glyph names (`Annex D.2`).

use pdf2::Document;

const FORM_TEXT: &[u8] = include_bytes!("fixtures/form-text.pdf");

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

#[test]
fn text_in_nested_form_xobjects_is_extracted() {
    let document = Document::open(FORM_TEXT.to_vec()).expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "Top\nOuter\nInner",
        "page content, a form with its own resources and matrix, and a nested form"
    );
    let spans = document.spans(&page).expect("spans");
    assert_eq!(
        spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<Vec<_>>(),
        vec!["Top", "Outer", "Inner"]
    );
    let hits = document.search("inner").expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].page, 0);
    assert_eq!(hits[0].hits[0].text, "Inner");
}

#[test]
fn ligature_glyph_names_resolve_through_differences() {
    let document = Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /MediaBox [0 0 300 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /Encoding << /Differences [65 /ff /ffi /ffl /st /longs /longst] >> >>",
        ),
        (
            4,
            "<< /Length 36 >>\nstream\nBT /F1 12 Tf 10 50 Td (ABCDEF) Tj ET\nendstream",
        ),
    ]))
    .expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "\u{FB00}\u{FB03}\u{FB04}\u{FB06}\u{017F}\u{FB05}"
    );
}
