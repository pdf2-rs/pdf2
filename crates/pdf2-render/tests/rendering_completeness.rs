//! Rendering-completeness additions: soft-mask `/BC`/`/TR`, shading `/BBox`/
//! `/Background`, `/ExtGState /Font`, and 32-bit sampled functions.
//!
//! Every page of `tests/fixtures/rendering-completeness.pdf` is arithmetic:
//! the expected colour comes from the operator or table entry, not a screenshot.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn render(page: usize) -> RenderedPage {
    let bytes = std::fs::read(repo("tests/fixtures/rendering-completeness.pdf")).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, page, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside")
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const MAGENTA: [u8; 4] = [255, 0, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];

fn close(actual: [u8; 4], expected: [u8; 3]) -> bool {
    (0..3).all(|channel| (i32::from(actual[channel]) - i32::from(expected[channel])).abs() <= 3)
}

#[test]
fn a_luminosity_soft_mask_backdrop_colour_shows_where_the_group_is_unpainted() {
    let rendered = render(0);
    // `/BC [1]` is white: the left half is painted black and hides; the right
    // half is unpainted, takes the white backdrop, and shows.
    assert_eq!(pixel(&rendered, 60, 100), WHITE);
    assert_eq!(pixel(&rendered, 150, 100), MAGENTA);
    assert_eq!(rendered.report.to_string(), "all operators supported");
}

#[test]
fn a_soft_mask_transfer_function_inverts_luminosity() {
    let rendered = render(1);
    // `/TR` maps 0 to 1 and 1 to 0, so the left (black) half now shows and the
    // right (white backdrop) half hides.
    assert_eq!(pixel(&rendered, 60, 100), MAGENTA);
    assert_eq!(pixel(&rendered, 150, 100), WHITE);
    assert_eq!(rendered.report.to_string(), "all operators supported");
}

#[test]
fn an_alpha_soft_mask_transfer_function_inverts_alpha() {
    let rendered = render(2);
    // The group paints white on the right half; `/TR` maps alpha 1 to 0 and
    // alpha 0 to 1, swapping the visible half.
    assert_eq!(pixel(&rendered, 60, 100), MAGENTA);
    assert_eq!(pixel(&rendered, 150, 100), WHITE);
    assert_eq!(rendered.report.to_string(), "all operators supported");
}

#[test]
fn sh_clips_to_its_bounding_box_and_ignores_the_background_colour() {
    let rendered = render(3);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the shading is painted: {}",
        rendered.report
    );
    // Outside `/BBox [50 50 150 150]` is untouched — white, not the green
    // `/Background` that only a shading pattern paints.
    assert_eq!(pixel(&rendered, 20, 100), WHITE);
    assert_eq!(pixel(&rendered, 180, 100), WHITE);
    assert_eq!(pixel(&rendered, 100, 20), WHITE);
    assert_eq!(pixel(&rendered, 100, 180), WHITE);
    // The middle is half red, half blue.
    assert!(
        close(pixel(&rendered, 100, 100), [128, 0, 128]),
        "middle: {:?}",
        pixel(&rendered, 100, 100)
    );
}

#[test]
fn a_shading_pattern_paints_its_background_outside_the_bounding_box() {
    let rendered = render(4);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the pattern is painted: {}",
        rendered.report
    );
    // `/Background [1 0 0]` fills the area outside the shading's bounding box.
    assert_eq!(pixel(&rendered, 20, 100), RED);
    assert_eq!(pixel(&rendered, 180, 100), RED);
    assert_eq!(pixel(&rendered, 100, 20), RED);
    // Inside is the green-to-blue gradient.
    assert!(
        close(pixel(&rendered, 100, 100), [0, 128, 128]),
        "middle: {:?}",
        pixel(&rendered, 100, 100)
    );
}

#[test]
fn extgstate_font_selects_the_same_font_and_size_as_tf() {
    let control = render(5);
    let state = render(6);
    assert_eq!(
        control.report.to_string(),
        "all operators supported",
        "{}",
        control.report
    );
    assert_eq!(
        state.report.to_string(),
        "all operators supported",
        "{}",
        state.report
    );
    let ink = control
        .canvas
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel.iter().any(|&channel| channel != 255))
        .count();
    assert!(ink > 100, "the control text drew ink: {ink}");
    assert_eq!(
        (control.canvas.width(), control.canvas.height()),
        (state.canvas.width(), state.canvas.height()),
        "same page size"
    );
    assert_eq!(
        control.canvas.pixels(),
        state.canvas.pixels(),
        "`/ExtGState /Font [font 24]` draws the same page as `/F1 24 Tf`"
    );
}

#[test]
fn a_thirty_two_bit_sampled_shading_function_interpolates_its_table() {
    let rendered = render(7);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the sampled shading is painted: {}",
        rendered.report
    );
    // Two 32-bit samples per output: black at x = 0 and white at x = 200, so
    // the middle is half white and the ends approach black and white.
    assert!(
        close(pixel(&rendered, 100, 100), [128, 128, 128]),
        "middle: {:?}",
        pixel(&rendered, 100, 100)
    );
    let dark = pixel(&rendered, 2, 100);
    let light = pixel(&rendered, 196, 100);
    assert!(dark[0] < 10, "near black at the start: {dark:?}");
    assert!(light[0] > 245, "near white at the end: {light:?}");
}
