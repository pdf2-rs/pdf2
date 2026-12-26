//! Type 3 text rendering modes 3–7 (ISO 32000-2 9.3.6).
//!
//! The charproc's black square occupies (20,20)–(120,120) in page space. A blue
//! rectangle afterwards covers x=0–70 over the same y range, leaving the square's
//! right half visible unless the mode suppresses the charproc. Its strip at x=10
//! lies outside the square, so painting there proves that no clip was added.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn render(page: usize) -> RenderedPage {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/tr-clip-type3.pdf");
    let document = Document::open(std::fs::read(&path).expect("fixture")).expect("open");
    render_page_number(&document, page, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

fn assert_clean(rendered: &RenderedPage, mode: u8) {
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "mode {mode} needs no unsupported-operator report: {}",
        rendered.report
    );
}

#[test]
fn modes_four_to_six_run_the_charproc_without_adding_a_clip() {
    for (page, mode) in [(0, 4), (1, 5), (2, 6)] {
        let rendered = render(page);
        assert_clean(&rendered, mode);
        assert_eq!(
            pixel(&rendered, 100, 100),
            BLACK,
            "mode {mode} leaves the uncovered charproc ink visible"
        );
        assert_eq!(
            pixel(&rendered, 40, 100),
            BLUE,
            "mode {mode} paints the rectangle over the square's left half"
        );
        assert_eq!(
            pixel(&rendered, 10, 100),
            BLUE,
            "mode {mode} does not clip the rectangle to the square"
        );
        assert_eq!(
            pixel(&rendered, 150, 100),
            WHITE,
            "mode {mode} leaves the page outside the rectangle untouched"
        );
    }
}

#[test]
fn modes_three_and_seven_run_no_charproc_and_add_no_clip() {
    for (page, mode) in [(3, 3), (4, 7)] {
        let rendered = render(page);
        assert_clean(&rendered, mode);
        assert_eq!(
            pixel(&rendered, 100, 100),
            WHITE,
            "mode {mode} cannot leave charproc ink under the uncovered half"
        );
        assert_eq!(
            pixel(&rendered, 40, 100),
            BLUE,
            "mode {mode} still paints the subsequent rectangle"
        );
        assert_eq!(
            pixel(&rendered, 10, 100),
            BLUE,
            "mode {mode} adds no clip outside the square"
        );
        assert_eq!(
            pixel(&rendered, 150, 100),
            WHITE,
            "mode {mode} leaves the page outside the rectangle untouched"
        );
    }
}
