//! Exact-pixel proofs for the wave-8 rendering completeness additions:
//! `/OCMD /VE` visibility expressions and single-group `/OCGs` (8.11.2.2),
//! image soft-mask `/Matte` unblending (11.6.5.2), soft-mask group `/Matrix`
//! and `/BBox` (11.6.5.1), isolated Form XObject transparency groups (11.6.6)
//! and blend modes over a transparent group backdrop (11.3.3).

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
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

#[test]
fn visibility_expressions_and_single_group_ocgs_drive_optional_content() {
    let rendered = render("oc-ve.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // Groups: 5 ON, 6 OFF. Each square is a different OCMD.
    let probes = [
        (17, RED, "And(ON, Not(OFF))"),
        (50, WHITE, "And(ON, OFF)"),
        (83, RED, "Not(OFF)"),
        (116, RED, "single OCG dictionary ON, AllOn"),
        (149, WHITE, "single OCG dictionary OFF, AllOn"),
        (182, RED, "/VE takes precedence over /OCGs and /P"),
        (215, RED, "Or(And(ON, OFF), Not(OFF))"),
    ];
    for (x, expected, why) in probes {
        assert_eq!(pixel(&rendered, x, 100), expected, "{why}");
    }
}

#[test]
fn image_soft_mask_matte_is_unblended_before_painting() {
    let rendered = render("image-matte.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // Stored c' = (128, 0, 0), matte black, alpha 128/255. Unblended source is
    // red; 128/255 red over white is (255, 127, 127). Leaving c' pre-blended
    // gives red 191 instead of 255.
    let centre = pixel(&rendered, 100, 100);
    assert_eq!(
        centre,
        [255, 127, 127, 255],
        "the matte was removed before alpha compositing: {centre:?}"
    );
}

#[test]
fn soft_mask_group_matrix_and_bbox_are_applied() {
    let rendered = render("soft-mask-transform.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // The mask form paints white over 0..150, clipped to /BBox 0..100 and
    // translated by /Matrix +50: white covers page x 50..150 only, over a
    // green page with the red square masked.
    assert_eq!(pixel(&rendered, 100, 100), RED, "inside mask and BBox");
    assert_eq!(
        pixel(&rendered, 25, 100),
        GREEN,
        "left of the translated mask"
    );
    assert_eq!(
        pixel(&rendered, 175, 100),
        GREEN,
        "right of the clipped mask"
    );
}

#[test]
fn isolated_form_group_prevents_multiply_against_the_page() {
    let rendered = render("form-group.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // /I true: the multiply shape sees transparent inside the group, so its
    // blue survives and composites onto the red page as blue. /I false blends
    // multiply blue directly with the red backdrop: black.
    assert_eq!(pixel(&rendered, 50, 150), BLUE, "isolated form group");
    assert_eq!(pixel(&rendered, 130, 150), BLACK, "non-isolated form group");
    assert_eq!(pixel(&rendered, 5, 5), RED, "page background");
}

#[test]
fn a_blend_mode_over_a_transparent_group_backdrop_keeps_the_source() {
    let rendered = render("group-blend.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // Multiply blue into the transparent group buffer: a zero-alpha backdrop
    // contributes no colour, so the group holds blue and composites onto the
    // white page as blue. Blending against transparent black would make black.
    assert_eq!(pixel(&rendered, 50, 150), BLUE, "multiply over transparent");
    assert_eq!(pixel(&rendered, 5, 5), WHITE, "page background");
}
