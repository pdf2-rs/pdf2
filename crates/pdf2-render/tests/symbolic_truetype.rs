//! Windows symbolic `(3,0)` cmaps on simple TrueType fonts.
//!
//! The generated A and B outlines share their geometry but differ in the
//! top-left cell: A is white there and B is black. At 100 pt on a 200×100 page,
//! `(26, 15)` probes that cell and `(36, 15)` proves the glyph is not blank.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn document() -> Document {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/symbolic-truetype.pdf");
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    Document::open(bytes).expect("open symbolic TrueType fixture")
}

fn render(document: &Document, page: usize) -> RenderedPage {
    render_page_number(document, page, &RenderOptions::default()).expect("render page")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("probe in bounds")
}

fn clean(rendered: &RenderedPage) {
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
}

fn assert_b(rendered: &RenderedPage) {
    clean(rendered);
    assert_eq!(pixel(rendered, 26, 15), BLACK, "B fills its top-left cell");
    assert_eq!(pixel(rendered, 36, 15), BLACK, "B has ink in the next cell");
}

fn assert_a(rendered: &RenderedPage) {
    clean(rendered);
    assert_eq!(pixel(rendered, 26, 15), WHITE, "A clears its top-left cell");
    assert_eq!(pixel(rendered, 36, 15), BLACK, "A has ink in the next cell");
}

#[test]
fn symbolic_cmap_draws_without_an_encoding() {
    let document = document();
    let symbol_only = render(&document, 0);
    assert_b(&symbol_only);
    let dual_symbolic = render(&document, 1);
    assert_b(&dual_symbolic);
    assert_eq!(symbol_only.canvas.pixels(), dual_symbolic.canvas.pixels());
}

#[test]
fn dual_cmap_flags_control_precedence_and_cache_identity() {
    let document = document();
    // Populate the thread-local embedded cache with the symbolic variant first.
    // Pages 1 and 2 carry identical bytes and StandardEncoding; only /Flags 4
    // differs, so reusing that entry would incorrectly paint B on page 2.
    let symbolic = render(&document, 1);
    assert_b(&symbolic);
    let plain = render(&document, 2);
    assert_a(&plain);
    assert_ne!(symbolic.canvas.pixels(), plain.canvas.pixels());

    let win_ansi = render(&document, 3);
    assert_a(&win_ansi);
    assert_eq!(plain.canvas.pixels(), win_ansi.canvas.pixels());
}

#[test]
fn unconsultable_and_missing_cmaps_keep_their_exact_refusals() {
    let document = document();
    for page in [4, 5] {
        let rendered = render(&document, page);
        assert_eq!(
            rendered.report.to_string(),
            "font:TrueType-without-cmap×1",
            "page {page}: {}",
            rendered.report
        );
        assert!(
            rendered.canvas.is_blank(),
            "page {page} must not guess glyphs"
        );
    }
}
