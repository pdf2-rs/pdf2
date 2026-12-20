//! Type 0 fonts whose `/Encoding` is an embedded CMap stream: extraction splits
//! by the CMap code space, maps codes to CIDs for `/W` widths, takes text from
//! `/ToUnicode` or a `usecmap` predefined table, and refuses a font with neither.

use pdf2::Document;

fn pdf(objects: &[(u32, Vec<u8>)]) -> Vec<u8> {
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

fn stream(data: &[u8], extra: &str) -> Vec<u8> {
    let mut out = format!("<< /Length {} {extra} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn document(cmap: &str, to_unicode: Option<&str>, content: &str) -> Document {
    let mut objects: Vec<(u32, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (4, stream(content.as_bytes(), "")),
        (
            5,
            if to_unicode.is_some() {
                b"<< /Type /Font /Subtype /Type0 /BaseFont /Embedded /Encoding 8 0 R \
                  /DescendantFonts [6 0 R] /ToUnicode 9 0 R >>"
                    .to_vec()
            } else {
                b"<< /Type /Font /Subtype /Type0 /BaseFont /Embedded /Encoding 8 0 R \
                  /DescendantFonts [6 0 R] >>"
                    .to_vec()
            },
        ),
        (
            6,
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Embedded \
              /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
              /DW 1000 /W [100 [500] 200 [1500] 300 [400]] >>"
                .to_vec(),
        ),
        (8, stream(cmap.as_bytes(), "")),
    ];
    if let Some(to_unicode) = to_unicode {
        objects.push((9, stream(to_unicode.as_bytes(), "")));
    }
    Document::open(pdf(&objects)).expect("document opens")
}

fn cmap_one_and_two_bytes() -> &'static str {
    "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
/CMapName /Embedded-H def\n/WMode 0 def\n\
2 begincodespacerange\n<00> <7F>\n<8000> <FFFF>\nendcodespacerange\n\
3 begincidchar\n<41> 100\n<42> 300\n<8001> 200\nendcidchar\n\
endcmap\nend\nend\n"
}

fn to_unicode_for_codes() -> &'static str {
    "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
2 begincodespacerange\n<00> <FF>\n<0000> <FFFF>\nendcodespacerange\n\
3 beginbfchar\n<41> <0048>\n<8001> <0069>\n<42> <0021>\nendbfchar\n\
endcmap\nend\nend\n"
}

#[test]
fn embedded_cmap_extracts_text_and_uses_cid_widths() {
    // Codes: 0x41 (one byte -> CID 100 -> 'H'), 0x8001 (two bytes -> CID 200
    // -> 'i'), 0x42 (one byte -> CID 300 -> '!'). The font's /W puts the advances
    // on the CIDs, so the line is (0.5 + 1.5 + 0.4) * 10 = 24 pt wide.
    let document = document(
        cmap_one_and_two_bytes(),
        Some(to_unicode_for_codes()),
        "BT /F1 10 Tf 10 50 Td <41 8001 42> Tj ET",
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "Hi!");
    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].text, "Hi!");
    assert!(
        (spans[0].bounds.width() - 24.0).abs() < 0.01,
        "advances come from /W indexed by CID: {}",
        spans[0].bounds.width()
    );
}

#[test]
fn embedded_cmap_usecmap_predefined_supplies_text_without_to_unicode() {
    let cmap = "\
/90ms-RKSJ-H usecmap\n\
endcmap\n";
    let document = document(cmap, None, "BT /F1 10 Tf 10 50 Td <93FA967B> Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "\u{65E5}\u{672C}"
    );
}

#[test]
fn embedded_cmap_without_a_text_source_is_refused_by_name() {
    let document = document(
        cmap_one_and_two_bytes(),
        None,
        "BT /F1 10 Tf 10 50 Td <41> Tj ET",
    );
    let page = document.page(0).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("no ToUnicode and no predefined base text");
    assert!(
        error
            .to_string()
            .contains("embedded CMap-encoded composite (Type0) fonts"),
        "{error}"
    );
}

#[test]
fn malformed_embedded_cmap_is_reported_as_malformed() {
    let document = document(
        "1 begincodespacerange <00> <FF> endcodespacerange 1 begincidchar <41> endcidchar",
        Some(to_unicode_for_codes()),
        "BT /F1 10 Tf 10 50 Td <41> Tj ET",
    );
    let page = document.page(0).expect("page");
    let error = document.extract_text(&page).expect_err("malformed CMap");
    assert!(matches!(error, pdf2::Error::Malformed { .. }), "{error}");
}
