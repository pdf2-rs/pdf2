//! Exact checks for the wave-12 rendering additions: direct device/`Pattern`
//! colour space names and initial colours in `cs`/`CS` (8.6.3, 8.6.8 Table 74),
//! `/DefaultGray` and `/DefaultRGB` remapping (8.6.5.6), zero-width hairline
//! strokes (8.4.3.2), and Type 3 named base encodings (9.6.5).

mod common;

use std::path::{Path, PathBuf};

use common::cmyk_expectations as expected;
use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn render(name: &str, page: usize) -> RenderedPage {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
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

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GRAY_64: [u8; 4] = [64, 64, 64, 255];
const SRGB_HALF: [u8; 4] = [188, 188, 188, 255];

#[test]
fn cs_direct_names_select_device_spaces_and_initialize_the_colour() {
    let page = render("colour-operator-space.pdf", 0);
    clean(&page);
    // `1 0 0 rg /DeviceRGB cs`: the direct DeviceRGB name resolves without a
    // resource entry, and `cs` resets the colour to black (Table 74).
    assert_eq!(pixel(&page, 10, 50), BLACK, "DeviceRGB initial colour");
    // `/DeviceGray cs 0.25 sc`: direct DeviceGray, then 0.25 in gray.
    assert_eq!(pixel(&page, 30, 50), GRAY_64, "DeviceGray 0.25");
    // `/DeviceCMYK cs` starts at [0 0 0 1], through the selected space.
    assert_eq!(
        pixel(&page, 50, 50),
        expected::opaque(expected::BLACK),
        "DeviceCMYK initial colour"
    );
    // `/DeviceCMYK cs 1 0 0 0 sc`: full cyan ink.
    assert_eq!(
        pixel(&page, 70, 50),
        expected::opaque(expected::CYAN),
        "DeviceCMYK 1 0 0 0"
    );
    // `/Pattern cs`: the initial pattern paints nothing — the previous blue
    // fill must not survive the space change.
    assert_eq!(pixel(&page, 90, 50), WHITE, "Pattern cs initial is blank");
    // A pattern named by `scn` after the direct `/Pattern cs` paints its tile.
    assert_eq!(pixel(&page, 110, 50), RED, "/Pattern cs /P scn");

    let named = render("colour-operator-space.pdf", 1);
    clean(&named);
    // `/Sep cs` with no `sc` starts at tint 1.0 (Table 74), which the tint
    // function maps to green.
    assert_eq!(pixel(&named, 10, 10), GREEN, "Separation initial tint 1");
    // `/I cs` with no `sc` starts at index 0, the palette's red entry.
    assert_eq!(pixel(&named, 30, 10), RED, "Indexed initial index 0");
    assert_eq!(pixel(&named, 50, 10), WHITE, "outside the fills");
}

#[test]
fn default_colour_spaces_remap_operators_images_shadings_and_inline_images() {
    let operators = render("default-device-spaces.pdf", 0);
    clean(&operators);
    // CalGray with the D65 white point and gamma 1: gray 0.5 is linear 0.5,
    // sRGB encoded to 188.
    assert_eq!(pixel(&operators, 10, 10), SRGB_HALF, "DefaultGray g");
    // DefaultRGB is a CalRGB whose matrix is the sRGB-to-XYZ one: 0.5 linear
    // per channel encodes to 188 instead of the unmanaged 128.
    assert_eq!(pixel(&operators, 30, 10), SRGB_HALF, "DefaultRGB rg");
    // Without DefaultCMYK, DeviceCMYK uses naive arithmetic or the opt-in
    // bundled profile selected by the build features.
    assert_eq!(
        pixel(&operators, 50, 10),
        expected::opaque(expected::DEVICE_HALF),
        "DeviceCMYK without DefaultCMYK"
    );
    assert_eq!(pixel(&operators, 70, 10), WHITE, "outside the fills");

    let image = render("default-device-spaces.pdf", 1);
    clean(&image);
    // The image's /ColorSpace /DeviceRGB is remapped to DefaultRGB: sample 128
    // (0.5) becomes 188.
    assert_eq!(pixel(&image, 10, 10), SRGB_HALF, "image DeviceRGB remap");

    let shading = render("default-device-spaces.pdf", 2);
    clean(&shading);
    // The shading's /ColorSpace /DeviceRGB is remapped the same way.
    assert_eq!(
        pixel(&shading, 10, 10),
        SRGB_HALF,
        "shading DeviceRGB remap"
    );

    let inline = render("default-device-spaces.pdf", 3);
    clean(&inline);
    // An inline image's /CS /RGB is remapped too.
    assert_eq!(pixel(&inline, 10, 10), SRGB_HALF, "inline RGB remap");
}

#[test]
fn zero_line_width_strokes_one_device_pixel() {
    let page = render("stroke-hairline.pdf", 0);
    clean(&page);
    // The line at y=0.5 runs on the device centre of row 19; a one-pixel
    // stroke covers that row exactly. Rows above and below stay white.
    assert_eq!(pixel(&page, 5, 19), BLACK, "hairline at row 19");
    assert_eq!(pixel(&page, 5, 18), WHITE, "row above the hairline");
    assert_eq!(pixel(&page, 1, 19), WHITE, "left of the hairline");
    assert_eq!(pixel(&page, 5, 14), BLACK, "second hairline at row 14");
    assert_eq!(pixel(&page, 5, 13), WHITE, "row above the second hairline");
    assert_eq!(pixel(&page, 11, 19), WHITE, "right of the hairline");
}

#[test]
fn type3_font_named_base_encoding_selects_char_procs() {
    let page = render("type3-base-encoding.pdf", 0);
    clean(&page);
    // `/Encoding /WinAnsiEncoding` maps code 65 to the character 'A', which
    // matches the /A char proc; code 66 selects /B. The glyphs are 50 units
    // wide and tall at font size 100 with the 0.001 font matrix.
    assert_eq!(pixel(&page, 30, 40), RED, "glyph A from WinAnsi 65");
    assert_eq!(pixel(&page, 80, 40), BLUE, "glyph B from WinAnsi 66");
    assert_eq!(pixel(&page, 5, 5), WHITE, "outside the glyphs");
    assert_eq!(pixel(&page, 120, 40), WHITE, "past glyph B");
    assert_eq!(pixel(&page, 80, 10), WHITE, "above the glyphs");
}
