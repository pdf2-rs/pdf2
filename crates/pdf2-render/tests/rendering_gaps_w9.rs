//! Exact-pixel tests for the wave-9 rendering completeness additions:
//! independent-resolution image `/SMask` (Table 143), `/BM` arrays (11.6.3),
//! `/ExtGState /LJ 2` bevel joins (Table 58), radial `/Domain` (Table 80) and
//! an annotation `/AS` naming an absent appearance state (12.5.5).

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn render(name: &str) -> RenderedPage {
    let bytes = std::fs::read(repo(&format!("tests/fixtures/{name}"))).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

#[test]
fn image_smask_can_have_its_own_resolution() {
    let rendered = render("smask-independent.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // The 8x8 red image has a 2x2 mask whose left column is white and right
    // column black, mapped across the same unit square: the left half shows.
    assert_eq!(pixel(&rendered, 50, 100), RED, "white mask half");
    assert_eq!(pixel(&rendered, 150, 100), WHITE, "black mask half");
}

#[test]
fn blend_mode_array_uses_the_first_recognized_mode() {
    let rendered = render("extgstate-bm-array.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // `/BM [/Bogus /Multiply]` blue over red is Multiply -> black; treating
    // the unknown first entry as the whole array would leave Normal -> blue.
    assert_eq!(pixel(&rendered, 100, 100), BLACK, "multiply blue over red");
    assert_eq!(pixel(&rendered, 5, 5), RED, "page background");
}

#[test]
fn extgstate_lj_two_strokes_a_bevel_join() {
    let rendered = render("extgstate-bevel.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // Same right-angle corner as calibration page 2: a bevel cuts the outer
    // square corner at (183, 175) but still paints the stroke at (175, 177).
    assert_eq!(pixel(&rendered, 183, 175), WHITE, "bevel cuts the corner");
    assert_eq!(pixel(&rendered, 175, 177), BLACK, "beveled stroke");
}

#[test]
fn radial_shading_domain_maps_the_function_argument() {
    let rendered = render("radial-domain.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // Centre (50.5, 99.5), r=100, Domain [0 0.5], function red->blue over
    // [0 1]: radius 50 gives t=0.25 -> (0.75, 0, 0.25); radius 80 gives
    // t=0.4 -> (0.6, 0, 0.4). Ignoring Domain would give (0.5, 0, 0.5) and
    // (0.2, 0, 0.8).
    assert_eq!(pixel(&rendered, 50, 100), RED, "centre is t=0");
    assert_eq!(
        pixel(&rendered, 100, 100),
        [191, 0, 64, 255],
        "radius 50 is t=0.25"
    );
    assert_eq!(
        pixel(&rendered, 130, 100),
        [153, 0, 102, 255],
        "radius 80 is t=0.4"
    );
}

#[test]
fn annotation_as_naming_a_missing_state_draws_nothing() {
    let rendered = render("annotation-missing-state.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // `/AS /Missing` selects no appearance stream; `/AS /On` and `/AS /Off`
    // still select their own states.
    assert_eq!(pixel(&rendered, 40, 160), WHITE, "missing state");
    assert_eq!(pixel(&rendered, 100, 160), GREEN, "/AS /On");
    assert_eq!(pixel(&rendered, 160, 160), RED, "/AS /Off");
}
