//! Text state spacing and scaling (`Tc`, `Tw`, `Tz`, `Ts`) in extraction.
//!
//! The renderer applies these operators when it paints; extraction must use the
//! same advances so spans and search rectangles agree with the painted page.

use pdf2::Document;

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

/// A one-page PDF using a font whose A, space and B are 5, 2.5 and 10 units at
/// 10 pt (`/Widths` covers A and B; `/MissingWidth` supplies the space).
fn document_with(content: &str) -> Document {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, &body),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /X /Encoding /WinAnsiEncoding \
             /FirstChar 65 /LastChar 66 /Widths [500 1000] /FontDescriptor 6 0 R >>",
        ),
        (
            6,
            "<< /Type /FontDescriptor /FontName /X /Flags 32 /MissingWidth 250 >>",
        ),
    ]))
    .expect("document opens")
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn character_spacing_and_horizontal_scaling_size_spans_and_matches() {
    // A=(5+2)*2=14, B=(10+2)*2=24: the span is 38 wide at x=100.
    let document = document_with("BT /F1 10 Tf 100 100 Td 2 Tc 200 Tz (AB) Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    assert_eq!(span.text, "AB");
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 138.0, "span x1");
    close(span.bounds.y0, 100.0, "span y0");
    close(span.bounds.y1, 110.0, "span y1");

    let matches = document.search_matches("B").expect("matches");
    let hit = &matches[0].matches[0];
    assert_eq!((hit.text.as_str(), hit.start, hit.end), ("B", 1, 2));
    close(hit.bounds.x0, 114.0, "match x0");
    close(hit.bounds.width(), 24.0, "match width");
    close(hit.bounds.y0, 100.0, "match y0");
    close(hit.bounds.height(), 10.0, "match height");
}

#[test]
fn word_spacing_widens_only_the_space_code() {
    // A=5, space=2.5+4, B=10: the span is 21.5 wide.
    let document = document_with("BT /F1 10 Tf 100 100 Td 4 Tw (A B) Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A B");
    let span = document.spans(&page).expect("spans").remove(0);
    assert_eq!(span.text, "A B");
    close(span.bounds.x1, 121.5, "span x1");

    let matches = document.search_matches("B").expect("matches");
    let hit = &matches[0].matches[0];
    close(hit.bounds.x0, 111.5, "match x0");
    close(hit.bounds.width(), 10.0, "match width");

    // Without `Tw` the same line keeps its default 17.5-unit width.
    let default = document_with("BT /F1 10 Tf 100 100 Td (A B) Tj ET");
    let page = default.page(0).expect("page");
    let span = default.spans(&page).expect("spans").remove(0);
    close(span.bounds.x1, 117.5, "default span x1");
}

#[test]
fn rise_shifts_span_and_match_boxes() {
    let document = document_with("BT /F1 10 Tf 100 100 Td 6 Ts (AB) Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 115.0, "span x1");
    close(span.bounds.y0, 106.0, "span y0");
    close(span.bounds.y1, 116.0, "span y1");

    let matches = document.search_matches("A").expect("matches");
    let hit = &matches[0].matches[0];
    close(hit.bounds.x0, 100.0, "match x0");
    close(hit.bounds.width(), 5.0, "match width");
    close(hit.bounds.y0, 106.0, "match y0");
    close(hit.bounds.height(), 10.0, "match height");
}

#[test]
fn quote_sets_spacing_and_q_restores_the_saved_state() {
    // `"` sets Tw=4 and Tc=2 then advances a line: A=7, space=2.5+4+2=8.5,
    // B=12, so the line is 27.5 wide and sits at y=88.
    let document = document_with("BT /F1 10 Tf 10 100 Td 12 TL 4 2 (A B) \" ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A B");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 10.0, "span x0");
    close(span.bounds.x1, 37.5, "span x1");
    close(span.bounds.y0, 88.0, "span y0");
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 25.5, "match x0");
    close(hit.bounds.width(), 12.0, "match width");

    // `q` saves spacing/scaling and `Q` restores the defaults.
    let document =
        document_with("BT /F1 10 Tf 10 100 Td 12 TL q 2 Tc 200 Tz (A) Tj Q T* (B) Tj ET");
    let spans = document
        .spans(&document.page(0).expect("page"))
        .expect("spans");
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].text, "A");
    close(spans[0].bounds.width(), 14.0, "scaled line width");
    assert_eq!(spans[1].text, "B");
    close(spans[1].bounds.width(), 10.0, "restored line width");
}

#[test]
fn switching_fonts_mid_line_keeps_the_pen_position() {
    // `Tf` selects the font and size only (9.3.2); it must not rewind the
    // text position to the line origin. A advances 5 and B advances 10.
    let content = "BT /F1 10 Tf 100 100 Td (A) Tj /F2 10 Tf (B) Tj ET";
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>",
        ),
        (4, &body),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /One /Encoding /WinAnsiEncoding \
             /FirstChar 65 /LastChar 65 /Widths [500] >>",
        ),
        (
            6,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Two /Encoding /WinAnsiEncoding \
             /FirstChar 66 /LastChar 66 /Widths [1000] >>",
        ),
    ]))
    .expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 115.0, "font switch keeps the advance");
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 105.0, "second font starts after the first");
    close(hit.bounds.width(), 10.0, "second font advance");
}

#[test]
fn q_restores_font_size_and_leading() {
    // `q` saves the text state (font, size, leading, rise) and `Q` restores
    // it; A stays 10 pt and 5 wide, and T* uses the 12-unit leading.
    let document =
        document_with("BT /F1 10 Tf 10 100 Td 12 TL q /F1 20 Tf 30 TL 20 Ts Q (A) Tj T* (B) Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A\nB");
    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 2);
    close(spans[0].bounds.width(), 5.0, "restored font size");
    close(spans[0].bounds.height(), 10.0, "restored em height");
    close(spans[1].bounds.y0, 88.0, "restored leading");

    // The font itself is text state: after Q the first font's encoding and
    // width apply again, not the second font's.
    let content = "BT /F1 10 Tf 100 100 Td q /F2 20 Tf Q (A) Tj ET";
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = Document::open(pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>",
        ),
        (4, &body),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /One /Encoding /WinAnsiEncoding \
             /FirstChar 65 /LastChar 65 /Widths [500] >>",
        ),
        (
            6,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Two \
             /Encoding << /Type /Encoding /Differences [65 /B] >> \
             /FirstChar 65 /LastChar 65 /Widths [2000] >>",
        ),
    ]))
    .expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.width(), 5.0, "restored font width");
    close(span.bounds.height(), 10.0, "restored font size");
}

#[test]
fn horizontal_scaling_scales_tj_adjustments() {
    // A advances 5*2=10; the -500 adjustment moves 0.5 em * 10 pt * 2 = 10 and
    // becomes a space; B then advances 20. The B match starts at 100+10+10.
    let document = document_with("BT /F1 10 Tf 100 100 Td 200 Tz [(A) -500 (B)] TJ ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A B");
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 120.0, "match x0");
    close(hit.bounds.width(), 20.0, "match width");
}

#[test]
fn small_and_positive_tj_adjustments_move_the_pen() {
    // `A` advances 5; a -150 adjustment (below WORD_GAP, so not a space) moves
    // the next origin 1.5 right, and `B` advances 10: the line ends at 116.5.
    let document = document_with("BT /F1 10 Tf 100 100 Td [(A) -150 (B)] TJ ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 116.5, "kerning widens the span");
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 106.5, "kerned match x0");
    close(hit.bounds.width(), 10.0, "kerned match width");

    // A positive adjustment moves the pen left: +200 at 10 pt is 2 units, so B
    // starts at 103 and the 5-unit A overlaps it by 2.
    let document = document_with("BT /F1 10 Tf 100 100 Td [(A) 200 (B)] TJ ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(
        span.bounds.x1,
        113.0,
        "positive adjustment tightens the span",
    );
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 103.0, "tightened match x0");
    close(hit.bounds.width(), 10.0, "tightened match width");
}

#[test]
fn unmapped_simple_codes_still_advance_positioned_text() {
    // WinAnsiEncoding has no glyph for 0x81: the code draws nothing, but its
    // `/MissingWidth` (2.5 units at 10 pt) still moves the pen. Span boxes and
    // per-character match boxes must both include that advance.
    let document = document_with("BT /F1 10 Tf 100 100 Td <418142> Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 117.5, "span x1");
    let matches = document.search_matches("B").expect("matches");
    let hit = &matches[0].matches[0];
    close(hit.bounds.x0, 107.5, "match x0");
    close(hit.bounds.width(), 10.0, "match width");
    close(hit.line.width(), 17.5, "match line width");
}

#[test]
fn a_leading_unmapped_code_offsets_the_first_match_box() {
    // 0x81 precedes A: A starts after the 2.5-unit missing width, not at the
    // line origin.
    let document = document_with("BT /F1 10 Tf 100 100 Td <814142> Tj ET");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    close(span.bounds.x0, 100.0, "span x0");
    close(span.bounds.x1, 117.5, "span x1");
    let hit = &document.search_matches("A").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 102.5, "match x0");
    close(hit.bounds.width(), 5.0, "match width");
    let hit = &document.search_matches("B").expect("matches")[0].matches[0];
    close(hit.bounds.x0, 107.5, "second match x0");
}
