//! Exact checks for the wave-11 rendering additions: unknown operators inside a
//! compatibility section (7.8.2), the initial DeviceGray colour space (8.6.8),
//! `/Indexed` colour spaces in content and shadings (8.6.6.3), and inline-image
//! colour space names resolved through `/Resources /ColorSpace` (8.9.7).

use std::path::{Path, PathBuf};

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
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

#[test]
fn compatibility_sections_ignore_unknown_operators_without_a_report() {
    // `BX 1 2 Gnarg EX`: an operator this renderer does not know inside a
    // compatibility section is ignored (7.8.2), not reported.
    let inside = render("compat-section.pdf", 0);
    clean(&inside);
    assert_eq!(pixel(&inside, 10, 30), BLUE, "known fill inside BX/EX");

    // The same unknown operator outside a compatibility section is reported.
    let outside = render("compat-section.pdf", 1);
    assert_eq!(
        outside.report.to_string(),
        "Gnarg×1",
        "outside: {}",
        outside.report
    );
    assert_eq!(pixel(&outside, 10, 30), RED, "fill still paints");
}

#[test]
fn colour_operators_before_cs_use_the_initial_device_gray_space() {
    let rendered = render("default-colour-space.pdf", 0);
    clean(&rendered);
    // 8.6.8: both current colour spaces start as DeviceGray, so `sc`, `scn`
    // and `SC` work with one operand before any `cs`/`CS`.
    assert_eq!(pixel(&rendered, 10, 50), [128, 128, 128, 255], "0.5 sc");
    assert_eq!(pixel(&rendered, 30, 50), [64, 64, 64, 255], "0.25 scn");
    assert_eq!(pixel(&rendered, 20, 20), [64, 64, 64, 255], "0.25 SC");
    assert_eq!(pixel(&rendered, 50, 50), WHITE, "outside the fills");
}

#[test]
fn indexed_colour_spaces_select_palette_entries_in_content_and_shadings() {
    let content = render("indexed-colour.pdf", 0);
    clean(&content);
    // The palette is red, green, blue; `sc` takes the raw index, and a real
    // index is rounded to the nearest integer (8.6.6.3).
    assert_eq!(pixel(&content, 10, 70), RED, "index 0");
    assert_eq!(pixel(&content, 30, 70), GREEN, "index 1");
    assert_eq!(pixel(&content, 50, 70), BLUE, "index 2");
    assert_eq!(pixel(&content, 70, 70), BLUE, "1.6 rounds to index 2");
    assert_eq!(pixel(&content, 40, 40), GREEN, "1 SC stroking index");

    let shading = render("indexed-colour.pdf", 1);
    clean(&shading);
    // An axial shading whose `/ColorSpace` is `/Indexed` and whose function
    // ranges over 0..2: the rounded index gives red, green and blue bands.
    assert_eq!(pixel(&shading, 10, 10), RED, "shading index 0");
    assert_eq!(pixel(&shading, 30, 10), GREEN, "shading index 1");
    assert_eq!(pixel(&shading, 50, 10), BLUE, "shading index 2");
}

#[test]
fn inline_image_named_colour_space_resolves_from_resources() {
    let rendered = render("inline-resource-colour.pdf", 0);
    clean(&rendered);
    // `/CS /Pal` is the page resource's `/Indexed` table: sample 0 is red and
    // sample 1 is green.
    assert_eq!(pixel(&rendered, 5, 10), RED, "palette entry 0");
    assert_eq!(pixel(&rendered, 15, 10), GREEN, "palette entry 1");
    assert_eq!(pixel(&rendered, 25, 10), WHITE, "outside the image");
}
