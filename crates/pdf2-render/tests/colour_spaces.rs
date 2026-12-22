//! Colour-space and annotation completeness, proved by arithmetic:
//! independent fill/stroke spaces and patterns, calibrated CIE spaces,
//! `/Separation`/`/DeviceN` images, high-bit-depth colour keys and annotation
//! `/CA`/`/BM`.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn render(page: usize) -> RenderedPage {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/colour-spaces.pdf");
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let document = Document::open(bytes).expect("open fixture");
    render_page_number(&document, page, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

fn clean(rendered: &RenderedPage) {
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
}

#[test]
fn fill_and_stroke_spaces_and_patterns_are_independent() {
    let rendered = render(0);
    clean(&rendered);
    // The B rectangle fills red through /Separation and strokes green through
    // /DeviceN: `cs` and `CS` select two different spaces at once.
    assert_eq!(pixel(&rendered, 30, 170), [255, 0, 0, 255], "Sep fill");
    assert_eq!(
        pixel(&rendered, 10, 170),
        [0, 255, 0, 255],
        "DeviceN stroke"
    );
    // Pattern fill: blue left half of each 10px cell, white gap.
    assert_eq!(pixel(&rendered, 102, 98), [0, 0, 255, 255], "tile ink");
    assert_eq!(pixel(&rendered, 108, 98), [255, 255, 255, 255], "tile gap");
    // A solid DeviceRGB fill after a pattern paints green, not the old tile.
    assert_eq!(pixel(&rendered, 120, 160), [0, 255, 0, 255], "solid fill");
    // A patterned stroke (SCN) paints P2's red/blue cells along the band.
    assert_eq!(pixel(&rendered, 142, 60), [255, 0, 0, 255], "stroke red");
    assert_eq!(pixel(&rendered, 148, 60), [0, 0, 255, 255], "stroke blue");
    // `B` with different fill and stroke patterns paints both (no early return).
    assert_eq!(pixel(&rendered, 152, 170), [0, 0, 255, 255], "fill tile");
    assert_eq!(pixel(&rendered, 142, 150), [255, 0, 0, 255], "stroke tile");
}

#[test]
fn calibrated_cie_spaces_convert_through_xyz() {
    let rendered = render(1);
    clean(&rendered);
    assert_eq!(
        pixel(&rendered, 30, 170),
        [128, 128, 128, 255],
        "DeviceGray"
    );
    // CalGray gamma 1 at 0.5: XYZ = D65 * 0.5, sRGB encodes 0.5 to 188.
    assert_eq!(
        pixel(&rendered, 80, 170),
        [188, 188, 188, 255],
        "CalGray g1"
    );
    // Gamma 2 at 0.5: linear 0.25, sRGB encodes to 137.
    assert_eq!(
        pixel(&rendered, 130, 170),
        [137, 137, 137, 255],
        "CalGray g2"
    );
    // CalRGB gamma 1 with the sRGB matrix: 0.5 grey encodes to 188.
    assert_eq!(
        pixel(&rendered, 180, 170),
        [188, 188, 188, 255],
        "CalRGB grey"
    );
    // The same CalRGB matrix on the primaries gives exact RGB corners.
    assert_eq!(pixel(&rendered, 30, 120), [255, 0, 0, 255], "CalRGB red");
    assert_eq!(pixel(&rendered, 80, 120), [0, 255, 0, 255], "CalRGB green");
    assert_eq!(pixel(&rendered, 130, 120), [0, 0, 255, 255], "CalRGB blue");
    // CalRGB gamma 2.2 at 0.5 red: linear 0.5^2.2 = 0.2176, encoded to 128.
    assert_eq!(pixel(&rendered, 30, 70), [128, 0, 0, 255], "CalRGB gamma");
    // A CalRGB axial shading at t = 0.5 gives linear red 0.5 -> 188.
    assert_eq!(
        pixel(&rendered, 180, 120),
        [188, 0, 0, 255],
        "CalRGB shading"
    );
}

#[test]
fn separation_devicen_and_calibrated_images_paint() {
    let rendered = render(2);
    clean(&rendered);
    assert_eq!(
        pixel(&rendered, 30, 160),
        [255, 0, 0, 255],
        "Separation top"
    );
    assert_eq!(
        pixel(&rendered, 30, 180),
        [0, 0, 0, 255],
        "Separation bottom"
    );
    assert_eq!(pixel(&rendered, 80, 160), [255, 0, 0, 255], "DeviceN red");
    assert_eq!(pixel(&rendered, 80, 180), [0, 255, 0, 255], "DeviceN green");
    assert_eq!(pixel(&rendered, 130, 160), [188, 188, 188, 255], "CalGray");
    assert_eq!(pixel(&rendered, 130, 180), [0, 0, 0, 255], "CalGray black");
    assert_eq!(pixel(&rendered, 170, 160), [255, 0, 0, 255], "CalRGB red");
    assert_eq!(pixel(&rendered, 190, 160), [0, 255, 0, 255], "CalRGB green");
    assert_eq!(pixel(&rendered, 170, 180), [0, 0, 255, 255], "CalRGB blue");
    assert_eq!(
        pixel(&rendered, 190, 180),
        [255, 255, 255, 255],
        "CalRGB white"
    );
}

#[test]
fn colour_keys_compare_full_width_samples() {
    let rendered = render(3);
    clean(&rendered);
    // 16-bit RGB over cyan: the keyed pure-red sample is hidden (cyan shows),
    // while blue, green and black paint.
    assert_eq!(
        pixel(&rendered, 30, 130),
        [0, 255, 255, 255],
        "16-bit keyed"
    );
    assert_eq!(pixel(&rendered, 70, 130), [0, 0, 255, 255], "16-bit blue");
    assert_eq!(pixel(&rendered, 30, 170), [0, 255, 0, 255], "16-bit green");
    assert_eq!(pixel(&rendered, 70, 170), [0, 0, 0, 255], "16-bit black");
    // 4-bit gray over magenta: the key value 15 is in the 0..15 sample range
    // and hides the widened white samples (0xFF), leaving black painted.
    assert_eq!(
        pixel(&rendered, 130, 130),
        [255, 0, 255, 255],
        "4-bit keyed"
    );
    assert_eq!(pixel(&rendered, 170, 130), [0, 0, 0, 255], "4-bit black");
    assert_eq!(pixel(&rendered, 130, 170), [0, 0, 0, 255], "4-bit black 2");
    assert_eq!(
        pixel(&rendered, 170, 170),
        [255, 0, 255, 255],
        "4-bit keyed 2"
    );
}

#[test]
fn annotation_opacity_and_blend_apply_to_the_appearance() {
    let rendered = render(4);
    clean(&rendered);
    // /CA 0.5 red over white is (255, 128, 128), the same arithmetic as /ca.
    assert_eq!(pixel(&rendered, 150, 100), [255, 128, 128, 255], "CA 0.5");
    // /BM /Multiply cyan over yellow is green.
    assert_eq!(pixel(&rendered, 50, 100), [0, 255, 0, 255], "Multiply");
    // Outside the annotation /BM rect the yellow page is untouched.
    assert_eq!(pixel(&rendered, 10, 100), [255, 255, 0, 255], "page yellow");
}
