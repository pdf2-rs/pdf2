use super::{Font, SimpleWidths};
use crate::encoding::Encoding;

fn widths(first: i64, values: &[f64], missing: f64) -> SimpleWidths {
    SimpleWidths {
        first,
        widths: values.to_vec(),
        missing,
        scale: 1.0,
    }
}

#[test]
fn a_code_takes_its_width_from_the_table_and_the_rest_from_missing_width() {
    let table = widths(65, &[500.0, 1000.0], 250.0);
    assert_eq!(table.advance(b'A'), Some(0.5), "the first entry is code 65");
    assert_eq!(table.advance(b'B'), Some(1.0));
    assert_eq!(
        table.advance(b'C'),
        Some(0.25),
        "past the array: /MissingWidth"
    );
    assert_eq!(table.advance(b'@'), Some(0.25), "before the array too");
    let without = widths(65, &[500.0], 0.0);
    assert_eq!(without.advance(b'Z'), None, "no width, no guess");
}

#[test]
fn a_simple_font_reports_one_advance_per_code_it_states() {
    let font = Font::Simple {
        encoding: Encoding::win_ansi(),
        widths: Some(widths(65, &[500.0, 600.0], 0.0)),
        to_unicode: None,
    };
    let mut budget = super::content_budget::TextBudget::new();
    let (text, pieces) = font.pieces(b"AB", &mut budget).expect("pieces");
    assert_eq!(text, "AB");
    assert_eq!(pieces.len(), 2);
    assert_eq!(
        (pieces[0].0, pieces[0].2),
        (1, false),
        "one character per code"
    );
    assert!((pieces[0].1 - 0.5).abs() < 1e-9);
    assert!((pieces[1].1 - 0.6).abs() < 1e-9);
    let (text, advance, codes, spaces) = font.decode(b"AB", &mut budget).expect("decode");
    assert_eq!((text.as_str(), codes, spaces), ("AB", 2, 0));
    assert!(
        (advance - 1.1).abs() < 1e-9,
        "the total is the entries' sum"
    );
}

/// A one-page PDF around `(object number, body)` pairs.
fn document(objects: &[(u32, &str)]) -> crate::Document {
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
    crate::Document::open(out).expect("the test document opens")
}

#[test]
fn a_run_keeps_one_advance_per_character_when_asked() {
    // Two codes of 500 and 1000 units at 10 pt: the line's characters advance
    // by 5 and 10 units, which is what a hit's rectangle is cut from.
    let content = "BT /F1 10 Tf 10 10 Td (AB) Tj ET";
    let document = document(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
                 /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (
            4,
            &format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ),
        (
            5,
            "<< /Type /Font /Subtype /Type1 /BaseFont /X /Encoding /WinAnsiEncoding \
                 /FirstChar 65 /Widths [500 1000] >>",
        ),
    ]);
    let page = document.page(0).expect("page");
    let mut scratch = super::TextScratch::default();
    let lines = super::TextInterpreter::new(&document, page.resources.as_ref())
        .with_positions()
        .run_with_scratch("BT /F1 10 Tf 10 10 Td (AB) Tj ET".as_bytes(), &mut scratch)
        .expect("the content runs");
    let line = lines.first().expect("one line");
    assert_eq!(line.text, "AB");
    assert_eq!(line.advances.len(), 2, "one advance per character");
    assert!((line.advances[0] - 5.0).abs() < 1e-9, "0.5 em of 10 pt");
    assert!((line.advances[1] - 10.0).abs() < 1e-9, "1 em of 10 pt");
    assert!((line.advance - 15.0).abs() < 1e-9, "and the line's total");
}

#[test]
fn offsets_survive_a_character_whose_lowercase_is_longer() {
    // `İ` lowercases to two code points, so a byte offset in the folded string is
    // not one in the original: the map is what keeps a match on the right
    // characters. No fixture can carry such a character, so this is the
    // function's own test.
    let (folded, origin) = super::content_search::fold_with_origin("İstanbul");
    assert!(folded.starts_with("i\u{307}stanbul"), "folded: {folded}");
    let at = folded.find("stan").expect("the needle folds in");
    let first = origin[at];
    let last = origin[at + 3];
    assert_eq!(
        (first, last),
        (1, 4),
        "the characters 'stan' in the original"
    );
    let taken: String = "İstanbul"
        .chars()
        .skip(first)
        .take(last + 1 - first)
        .collect();
    assert_eq!(
        taken, "stan",
        "and the offsets name exactly those characters"
    );
}

#[test]
fn matches_use_original_case_and_character_offsets() {
    let mut ascii = Vec::new();
    super::content_search::for_each_match("Hello HELLO", "hello", |first, last, text| {
        ascii.push((first, last, text));
    });
    assert_eq!(
        ascii,
        [
            (0, 5, String::from("Hello")),
            (6, 11, String::from("HELLO"))
        ],
        "ASCII offsets are unchanged by folding and the match keeps its case"
    );

    let mut folded = Vec::new();
    super::content_search::for_each_match("İstanbul", "stan", |first, last, text| {
        folded.push((first, last, text));
    });
    assert_eq!(
        folded,
        [(1, 5, String::from("stan"))],
        "non-ASCII offsets stay in original characters through the origin map"
    );

    let mut overlapping = Vec::new();
    super::content_search::for_each_match("aaaa", "aa", |first, last, text| {
        overlapping.push((first, last, text));
    });
    assert_eq!(
        overlapping,
        [(0, 2, String::from("aa")), (2, 4, String::from("aa"))],
        "a match advances past its end, so the next starts there without overlapping"
    );

    let mut non_ascii_needle = Vec::new();
    super::content_search::for_each_match("ABC", "İ", |first, last, text| {
        non_ascii_needle.push((first, last, text));
    });
    assert!(
        non_ascii_needle.is_empty(),
        "a folded needle with a non-ASCII byte cannot match ASCII text"
    );
}

#[test]
fn a_simple_font_without_widths_still_reads_its_text_and_no_advance() {
    let font = Font::Simple {
        encoding: Encoding::win_ansi(),
        widths: None,
        to_unicode: None,
    };
    let mut budget = super::content_budget::TextBudget::new();
    let (text, advance, codes, _) = font.decode(b"Hi", &mut budget).expect("decode");
    assert_eq!((text.as_str(), codes), ("Hi", 2));
    assert_eq!(advance, 0.0, "the caller's estimate applies");
}
