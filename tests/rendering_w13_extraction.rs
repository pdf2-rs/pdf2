//! Wave-13 extraction coverage: simple-font `/ToUnicode` maps (9.10.3),
//! Type 3 `/FontMatrix` scaling of `/Widths` into text space (9.6.5), and
//! Adobe Glyph List names in `/Differences` (Annex D).

use std::path::{Path, PathBuf};

use pdf2::Document;

fn open(name: &str) -> Document {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    Document::open(bytes).expect("open fixture")
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn simple_font_tounicode_replaces_the_encoding_and_expands_codes() {
    let document = open("simple-tounicode.pdf");
    let page = document.page(0).expect("page");
    // The WinAnsi encoding would read ABCD; `/ToUnicode` maps A to Ω, B to
    // "fi" (two characters), and the bfrange C..D to a/b.
    assert_eq!(document.extract_text(&page).expect("text"), "Ωfiab");
    let span = document.spans(&page).expect("spans").remove(0);
    assert_eq!(span.text, "Ωfiab");
    // Four codes, each 0.6 em at 20 pt = 12 pt, starting at x = 10.
    close(span.bounds.x0, 10.0, "span x0");
    close(span.bounds.x1, 58.0, "span x1");
}

#[test]
fn type3_font_matrix_scales_extracted_advances() {
    let document = open("type3-font-matrix.pdf");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "AB");
    let span = document.spans(&page).expect("spans").remove(0);
    assert_eq!(span.text, "AB");
    // `/Widths [500 500]` in glyph space and `/FontMatrix [0.002 ...]` make
    // each glyph 1 em wide at 50 pt: two glyphs span 100 pt from x = 20.
    close(span.bounds.x0, 20.0, "span x0");
    close(span.bounds.x1, 120.0, "span x1");
}

#[test]
fn differences_resolve_adobe_glyph_list_names() {
    let document = open("glyph-names.pdf");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "\u{0141}\u{0153}\u{0192}\u{2039}\u{2030}\u{20AC}\u{2212}\u{00C6}\u{2022}\u{00AE}"
    );
}
