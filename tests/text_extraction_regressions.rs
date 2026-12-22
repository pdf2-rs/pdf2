//! Regression tests for composite-font word spacing and `/ToUnicode`
//! supplementary-plane text.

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

fn stream(data: &str) -> Vec<u8> {
    format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len()).into_bytes()
}

fn document(font: &str, descendant: &str, content: &str, extra: Vec<(u32, Vec<u8>)>) -> Document {
    let mut objects = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (4, stream(content)),
        (5, font.as_bytes().to_vec()),
        (6, descendant.as_bytes().to_vec()),
    ];
    objects.extend(extra);
    Document::open(pdf(&objects)).expect("document opens")
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn word_spacing_applies_to_a_single_byte_space_in_a_composite_font() {
    let font = "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding 7 0 R \
                /DescendantFonts [6 0 R] /ToUnicode 8 0 R >>";
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /DW 1000 >>";
    let encoding = "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
3 begincidchar\n<41> 100\n<20> 200\n<42> 300\nendcidchar\n\
endcmap\nend\nend\n";
    let to_unicode = "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
3 beginbfchar\n<41> <0041>\n<20> <0020>\n<42> <0042>\nendbfchar\n\
endcmap\nend\nend\n";
    // A (10 pt), single-byte space 0x20 (10 + Tw 4), B (10 pt).
    let document = document(
        font,
        descendant,
        "BT /F1 10 Tf 100 100 Td 4 Tw <412042> Tj ET",
        vec![(7, stream(encoding)), (8, stream(to_unicode))],
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A B");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 134.0, "span x1");
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 124.0, "match x0");
    close(hit.bounds.width(), 10.0, "match width");
}

#[test]
fn indirect_w_widths_resolve_to_their_numbers() {
    let font = "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H \
                /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>";
    let descendant =
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /DW 1000 /W [1 2 8 0 R] >>";
    let to_unicode = "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
2 beginbfchar\n<0001> <0041>\n<0002> <0042>\nendbfchar\n\
endcmap\nend\nend\n";
    let document = document(
        font,
        descendant,
        "BT /F1 10 Tf 100 100 Td <00010002> Tj ET",
        vec![(7, stream(to_unicode)), (8, b"600".to_vec())],
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 112.0, "span x1");
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 106.0, "match x0");
    close(hit.bounds.width(), 6.0, "match width");
}

#[test]
fn to_unicode_decodes_a_utf16_surrogate_pair() {
    let font = "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H \
                /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>";
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /DW 1000 >>";
    let to_unicode = "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
1 beginbfchar\n<0001> <D83DDE00>\nendbfchar\n\
endcmap\nend\nend\n";
    let document = document(
        font,
        descendant,
        "BT /F1 10 Tf 100 100 Td <0001> Tj ET",
        vec![(7, stream(to_unicode))],
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "\u{1F600}");
    assert_eq!(document.search("😀").expect("search").len(), 1);
}
