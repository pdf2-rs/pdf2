//! `/ActualText` is a PDF text string (7.9.2, 14.9.4), not UTF-8.

use pdf2::Document;

/// A one-page PDF whose content stream is `content`, on a base-14 font.
fn page_with(content: &str) -> Vec<u8> {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let objects = [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
        ),
        (4, body),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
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
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn page_with_properties(content: &str) -> Vec<u8> {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let objects = [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> \
             /Properties << /MC0 << /ActualText 6 0 R >> >> >> >>"
                .to_string(),
        ),
        (4, body),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ),
        (6, "(replaced)".to_string()),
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
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn actual_text_resolves_named_properties_and_indirect_strings() {
    // BDC names /MC0 in /Resources /Properties; the property dictionary's
    // /ActualText is an indirect string object.
    let bytes = page_with_properties("BT /F1 12 Tf 10 50 Td /Span /MC0 BDC (X) Tj EMC ET");
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "replaced");

    // A direct property dictionary with an indirect /ActualText string.
    let bytes = page_with_properties(
        "BT /F1 12 Tf 10 50 Td /Span << /ActualText 6 0 R >> BDC (Y) Tj EMC ET",
    );
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "replaced");
}

#[test]
fn search_maps_folded_offsets_back_to_original_text() {
    // UTF-16BE "İstanbul": U+0130 lowercases to two code points (i + U+0307),
    // so folded byte offsets are not original byte offsets.
    let bytes = page_with(
        "BT /F1 12 Tf 10 50 Td /Span \
         << /ActualText <FEFF0130007300740061006E00620075006C> >> BDC (X) Tj EMC ET",
    );
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "İstanbul");
    let hits = document.search("stan").expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].hits.len(), 1);
    assert_eq!(hits[0].hits[0].text, "stan");
    let hits = document.search("İSTANBUL").expect("search");
    assert_eq!(hits[0].hits[0].text, "İstanbul");
}

#[test]
fn actual_text_does_not_keep_spaces_from_tj_adjustments() {
    // A wide TJ gap inside the marked sequence is replaced along with its
    // glyphs; it must not append a synthetic space to the line.
    let bytes = page_with(
        "BT /F1 12 Tf 10 50 Td (A) Tj \
         /Span << /ActualText (X) >> BDC [(B) -300 (C)] TJ EMC ET",
    );
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AX");
}

#[test]
fn actual_text_decodes_utf16be_and_pdfdoc_encoding() {
    // UTF-16BE "fi" behind the BOM: a PDF text string, not UTF-8 bytes.
    let bytes = page_with(
        "BT /F1 12 Tf 10 50 Td (Pro) Tj \
         /Span << /ActualText <FEFF00660069> >> BDC (X) Tj EMC (le) Tj ET",
    );
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "Profile");

    // PDFDocEncoding 0x80 is U+2022 (bullet), not an invalid UTF-8 byte.
    let bytes = page_with("BT /F1 12 Tf 10 50 Td /Span << /ActualText <80> >> BDC (X) Tj EMC ET");
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "\u{2022}");
}

#[test]
fn actual_text_decodes_a_pdf2_utf8_bom_string() {
    // ISO 32000-2 7.9.2.2 allows a text string in UTF-8 behind an EF BB BF BOM.
    let bytes = page_with(
        "BT /F1 12 Tf 10 50 Td /Span << /ActualText <EFBBBF636166C3A9> >> BDC (X) Tj EMC ET",
    );
    let document = Document::open(&bytes[..]).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "caf\u{e9}");
}
