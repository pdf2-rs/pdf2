//! Simple fonts with stated advances synthesize spaces from positioned gaps,
//! while fonts without widths keep the documented no-gap fallback.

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

fn with_font(content: &str, font: &str, extra: &[(u32, &str)]) -> Document {
    let body = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let mut objects = vec![
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
        ),
        (4, body),
        (5, font.to_string()),
    ];
    objects.extend(
        extra
            .iter()
            .map(|(number, body)| (*number, body.to_string())),
    );
    let refs: Vec<(u32, &str)> = objects
        .iter()
        .map(|(number, body)| (*number, body.as_str()))
        .collect();
    Document::open(pdf(&refs)).expect("document opens")
}

const WIDTHS_FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /X \
    /Encoding /WinAnsiEncoding /FirstChar 65 /Widths [500 500 500 500] >>";
const NO_WIDTHS_FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

#[test]
fn a_stated_width_font_turns_a_positioned_gap_into_a_space() {
    let content = "BT /F1 10 Tf 10 100 Td (AB) Tj 30 0 Td (CD) Tj ET";
    let document = with_font(content, WIDTHS_FONT, &[]);
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB CD");

    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 1);
    let span = &spans[0];
    assert_eq!(span.text, "AB CD");
    assert!(
        (span.bounds.x0 - 10.0).abs() < 0.01 && (span.bounds.width() - 40.0).abs() < 0.01,
        "the line box covers both runs and the gap: ({}, {})",
        span.bounds.x0,
        span.bounds.width()
    );

    let search = document.search("AB CD").expect("search");
    assert_eq!(search[0].hits[0].text, "AB CD");
    assert_eq!(search[0].hits[0].bounds, span.bounds);

    let matches = document.search_matches("CD").expect("matches");
    let hit = &matches[0].matches[0];
    assert_eq!(hit.text, "CD");
    assert_eq!((hit.start, hit.end), (3, 5));
    assert!(
        (hit.bounds.x0 - 40.0).abs() < 0.01 && (hit.bounds.width() - 10.0).abs() < 0.01,
        "the second run starts after the gap: ({}, {})",
        hit.bounds.x0,
        hit.bounds.width()
    );
}

#[test]
fn missing_width_alone_also_advances_the_pen() {
    let content = "BT /F1 10 Tf 10 100 Td (AB) Tj 30 0 Td (CD) Tj ET";
    let font = "<< /Type /Font /Subtype /Type1 /BaseFont /X \
        /Encoding /WinAnsiEncoding /FontDescriptor 6 0 R >>";
    let document = with_font(
        content,
        font,
        &[(
            6,
            "<< /Type /FontDescriptor /FontName /X /MissingWidth 500 >>",
        )],
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB CD");
    let span = &document.spans(&page).expect("spans")[0];
    assert!(
        (span.bounds.width() - 40.0).abs() < 0.01,
        "the descriptor's missing width sizes the line: {}",
        span.bounds.width()
    );
}

#[test]
fn a_font_without_stated_widths_keeps_no_gap_space_and_the_estimate() {
    let content = "BT /F1 10 Tf 10 100 Td (AB) Tj 30 0 Td (CD) Tj ET";
    let document = with_font(content, NO_WIDTHS_FONT, &[]);
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "ABCD");
    assert!(
        document.search("AB CD").expect("search").is_empty(),
        "a gap is not guessed without widths"
    );
    let span = &document.spans(&page).expect("spans")[0];
    assert!(
        (span.bounds.width() - 20.0).abs() < 0.01,
        "the half-em estimate stands: {}",
        span.bounds.width()
    );
}

#[test]
fn consecutive_runs_keep_their_combined_advance() {
    let content = "BT /F1 10 Tf 10 100 Td (AB) Tj (CD) Tj ET";
    let document = with_font(content, WIDTHS_FONT, &[]);
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "ABCD");
    let span = &document.spans(&page).expect("spans")[0];
    assert!(
        (span.bounds.width() - 20.0).abs() < 0.01,
        "both runs count in the line box: {}",
        span.bounds.width()
    );
    let matches = document.search_matches("CD").expect("matches");
    let hit = &matches[0].matches[0];
    assert!((hit.bounds.x0 - 20.0).abs() < 0.01);
    assert!((hit.bounds.width() - 10.0).abs() < 0.01);
}
