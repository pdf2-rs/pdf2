//! Vertical composite (Type0, `/WMode 1`) extraction: CMap code splitting,
//! `/W2`/`/DW2` advances, spans and search boxes, and refusal of malformed
//! vertical metrics.

use pdf2::{Document, Error};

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
    let mut out = format!("<< /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data.as_bytes());
    out.extend_from_slice(b"\nendstream");
    out
}

fn common_objects(content: &str, font: &str, descendant: &str) -> Vec<(u32, Vec<u8>)> {
    vec![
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
    ]
}

fn identity_map() -> &'static str {
    "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
3 beginbfchar\n<0001> <0041>\n<0002> <0042>\n<0003> <0043>\nendbfchar\n\
endcmap\nend\nend\n"
}

fn identity_v_document(descendant: &str, content: &str, with_to_unicode: bool) -> Document {
    let font = if with_to_unicode {
        "<< /Type /Font /Subtype /Type0 /BaseFont /V /Encoding /Identity-V \
         /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>"
    } else {
        "<< /Type /Font /Subtype /Type0 /BaseFont /V /Encoding /Identity-V \
         /DescendantFonts [6 0 R] >>"
    };
    let mut objects = common_objects(content, font, descendant);
    if with_to_unicode {
        objects.push((7, stream(identity_map())));
    }
    Document::open(pdf(&objects)).expect("document opens")
}

fn embedded_v_document(
    cmap: &str,
    to_unicode: Option<&str>,
    descendant: &str,
    content: &str,
) -> Document {
    let font = match to_unicode {
        Some(_) => {
            "<< /Type /Font /Subtype /Type0 /BaseFont /V /Encoding 7 0 R \
                    /DescendantFonts [6 0 R] /ToUnicode 8 0 R >>"
        }
        None => {
            "<< /Type /Font /Subtype /Type0 /BaseFont /V /Encoding 7 0 R \
                 /DescendantFonts [6 0 R] >>"
        }
    };
    let mut objects = common_objects(content, font, descendant);
    objects.push((7, stream(cmap)));
    if let Some(to_unicode) = to_unicode {
        objects.push((8, stream(to_unicode)));
    }
    Document::open(pdf(&objects)).expect("document opens")
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn identity_v_advances_by_w2_and_dw2_and_boxes_the_column() {
    // CID 1 takes /DW2's -1200 (14.4 pt at 12 pt), CID 2 the -1500 list entry
    // (18 pt), and CID 3 the -800 range (9.6 pt): 42 pt down from y = 700 in one
    // 12 pt-wide column centred on x = 100.
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 \
                      /DW2 [880 -1200] /W2 [2 [ -1500 300 800 ] 3 3 -800 300 800] >>";
    let document = identity_v_document(
        descendant,
        "BT /F1 12 Tf 100 700 Td <0001 0002 0003> Tj ET",
        true,
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "ABC");

    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].text, "ABC");
    let bounds = spans[0].bounds;
    close(bounds.x0, 94.0, "span x0");
    close(bounds.x1, 106.0, "span x1");
    close(bounds.y0, 658.0, "span y0");
    close(bounds.y1, 700.0, "span y1");

    let matches = document.search_matches("B").expect("matches");
    assert_eq!(matches.len(), 1);
    let hit = &matches[0].matches[0];
    assert_eq!((hit.text.as_str(), hit.start, hit.end), ("B", 1, 2));
    close(hit.bounds.x0, 94.0, "match x0");
    close(hit.bounds.x1, 106.0, "match x1");
    close(hit.bounds.y0, 667.6, "match y0");
    close(hit.bounds.y1, 685.6, "match y1");
}

#[test]
fn vertical_columns_read_top_to_bottom_then_left_to_right() {
    // Two columns share the top y = 700; the second starts 40 units right via
    // `Td`, so the existing line order puts the left column first.
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 >>";
    let document = identity_v_document(
        descendant,
        "BT /F1 12 Tf 100 700 Td <0001 0002> Tj 40 0 Td <0003> Tj ET",
        true,
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB\nC");
    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].text, "AB");
    assert_eq!(spans[1].text, "C");
    close(spans[0].bounds.x0, 94.0, "first column x0");
    close(spans[1].bounds.x0, 134.0, "second column x0");
}

#[test]
fn a_positioned_vertical_gap_becomes_a_space_in_text_and_advances() {
    // A = 10 pt, then Td moves 30 pt down where the pen expected 10: the 20 pt
    // gap becomes a space, and the line box spans the full 40 pt from y = 700.
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 >>";
    let document = identity_v_document(
        descendant,
        "BT /F1 10 Tf 100 700 Td <0001> Tj 0 -30 Td <0002> Tj ET",
        true,
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A B");
    let span = document.spans(&page).expect("spans").remove(0);
    assert_eq!(span.text, "A B");
    close(span.bounds.x0, 95.0, "span x0");
    close(span.bounds.x1, 105.0, "span x1");
    close(span.bounds.y0, 660.0, "span y0");
    close(span.bounds.y1, 700.0, "span y1");

    let matches = document.search_matches("B").expect("matches");
    let hit = &matches[0].matches[0];
    assert_eq!((hit.start, hit.end), (2, 3));
    close(hit.bounds.y0, 660.0, "match y0");
    close(hit.bounds.y1, 670.0, "match y1");
}

#[test]
fn embedded_cmap_wmode_one_splits_codes_and_uses_cid_vertical_metrics() {
    let cmap = "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
/CMapName /Vertical def\n/WMode 1 def\n\
2 begincodespacerange\n<00> <7F>\n<8000> <FFFF>\nendcodespacerange\n\
3 begincidchar\n<41> 100\n<8001> 200\n<42> 300\nendcidchar\n\
endcmap\nend\nend\n";
    let to_unicode = "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
2 begincodespacerange\n<00> <FF>\n<0000> <FFFF>\nendcodespacerange\n\
3 beginbfchar\n<41> <0048>\n<8001> <0069>\n<42> <0021>\nendbfchar\n\
endcmap\nend\nend\n";
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 \
                      /DW2 [880 -1000] /W2 [100 [ -800 300 800 ] 200 200 -1200 300 800] >>";
    let document = embedded_v_document(
        cmap,
        Some(to_unicode),
        descendant,
        "BT /F1 10 Tf 10 50 Td <41 8001 42> Tj ET",
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "Hi!");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 5.0, "span x0");
    close(span.bounds.x1, 15.0, "span x1");
    close(span.bounds.y0, 20.0, "span y0");
    close(span.bounds.y1, 50.0, "span y1");

    let matches = document.search_matches("i").expect("matches");
    let hit = &matches[0].matches[0];
    close(hit.bounds.y0, 30.0, "match y0");
    close(hit.bounds.y1, 42.0, "match y1");
}

#[test]
fn embedded_cmap_identity_v_base_is_vertical() {
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 >>";
    let document = embedded_v_document(
        "/Identity-V usecmap\nendcmap\n",
        Some(identity_map()),
        descendant,
        "BT /F1 10 Tf 10 50 Td <0001 0002> Tj ET",
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.y0, 30.0, "span y0");
    close(span.bounds.y1, 50.0, "span y1");
}

#[test]
fn malformed_vertical_metrics_are_reported_as_malformed() {
    let cases = [
        (
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 /DW2 [880] >>",
            "/DW2",
        ),
        (
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 \
              /W2 [1 [ -1000 300 ]] >>",
            "/W2",
        ),
        (
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 \
              /W2 [1 2 -1000 300] >>",
            "/W2",
        ),
    ];
    for (descendant, expected) in cases {
        let document = identity_v_document(descendant, "BT /F1 10 Tf 10 50 Td <0001> Tj ET", true);
        let page = document.page(0).expect("page");
        let error = document.extract_text(&page).expect_err("malformed metrics");
        assert!(matches!(error, Error::Malformed { .. }), "{error}");
        assert!(error.to_string().contains(expected), "{error}");
    }

    let invalid_wmode = "/CIDInit /ProcSet findresource begin\n12 dict begin\n\
                        /WMode 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
                        endcmap\nend\nend\n";
    let document = embedded_v_document(
        invalid_wmode,
        Some(identity_map()),
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 >>",
        "BT /F1 10 Tf 10 50 Td <0001> Tj ET",
    );
    let page = document.page(0).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("invalid WMode is malformed");
    assert!(matches!(error, Error::Malformed { .. }), "{error}");
    assert!(error.to_string().contains("WMode"), "{error}");
}

#[test]
fn vertical_fonts_without_text_or_shipped_cmap_are_refused_by_name() {
    let document = identity_v_document(
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 >>",
        "BT /F1 10 Tf 10 50 Td <0001> Tj ET",
        false,
    );
    let page = document.page(0).expect("page");
    let error = document.extract_text(&page).expect_err("no ToUnicode");
    assert!(
        error.to_string().contains("without a /ToUnicode map"),
        "{error}"
    );

    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\n\
                /WMode 1 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
                endcmap\nend\nend\n";
    let document = embedded_v_document(
        cmap,
        None,
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 >>",
        "BT /F1 10 Tf 10 50 Td <01> Tj ET",
    );
    let page = document.page(0).expect("page");
    let error = document.extract_text(&page).expect_err("no text source");
    assert!(
        error
            .to_string()
            .contains("embedded CMap-encoded composite (Type0) fonts"),
        "{error}"
    );
}

#[cfg(feature = "cns")]
#[test]
fn a_predefined_vertical_cmap_advances_down_by_dw2_default() {
    let font = "<< /Type /Font /Subtype /Type0 /BaseFont /V /Encoding /CNS-EUC-V \
                /DescendantFonts [6 0 R] >>";
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /V /DW 1000 >>";
    let objects = common_objects(
        "BT /F1 12 Tf 50 100 Td <A1A1 A1A2 A1A3 A1A4> Tj ET",
        font,
        descendant,
    );
    let document = Document::open(pdf(&objects)).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "\u{3000}，、。"
    );
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 44.0, "span x0");
    close(span.bounds.x1, 56.0, "span x1");
    close(span.bounds.y0, 52.0, "span y0");
    close(span.bounds.y1, 100.0, "span y1");
}
