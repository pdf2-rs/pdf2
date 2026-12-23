//! Exact checks for the wave-13 rendering additions: Type 3 `/FontMatrix`
//! scaling advances (9.6.5), Type 1 `/FontMatrix` scaling outlines (9.6.2),
//! Adobe Glyph List names in `/Differences`, and flatness (`i`, `/FL`).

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
const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

#[test]
fn type3_font_matrix_scales_glyph_advances() {
    let page = render("type3-font-matrix.pdf", 0);
    clean(&page);
    // At 50 pt and FontMatrix 0.002, glyph A is 25 pt wide at x 20..45 and the
    // 500-unit width advances 50 pt, so B's stripe starts at x = 70.
    assert_eq!(pixel(&page, 30, 60), GREEN, "glyph A");
    assert_eq!(pixel(&page, 75, 60), GREEN, "glyph B at the scaled advance");
    assert_eq!(pixel(&page, 55, 60), WHITE, "between the glyphs");
    assert_eq!(pixel(&page, 90, 60), WHITE, "past glyph B");
}

#[test]
fn type1_font_matrix_scales_outlines() {
    let page = render("type1-font-matrix.pdf", 0);
    clean(&page);
    // FontMatrix 0.002 at 50 pt turns the 250-unit box into 25 pt at
    // x/y 20..45 (device rows 55..80); a 0.001 assumption would stop at 32.5.
    assert_eq!(pixel(&page, 40, 60), RED, "inside the scaled box");
    assert_eq!(
        pixel(&page, 25, 75),
        RED,
        "inside the scaled box lower left"
    );
    assert_eq!(pixel(&page, 80, 60), WHITE, "past the scaled glyph");
}

#[test]
fn differences_resolve_adobe_glyph_list_names_in_rendering() {
    let page = render("glyph-names.pdf", 0);
    clean(&page);
    let ink = page
        .canvas
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| **pixel != WHITE)
        .count();
    // Ten named glyphs: a mapping that only knew `bullet` and `registered`
    // would draw two of them and leave the page almost empty.
    assert!(ink > 500, "expected the named glyphs to draw, ink = {ink}");
}

#[test]
fn flatness_tolerance_coarsens_curve_flattening() {
    let default = render("flatness.pdf", 0);
    clean(&default);
    // The cubic bulges to y ≈ 72.5 at x = 50: pixel row 35 samples y ≈ 64.5.
    assert_eq!(
        pixel(&default, 50, 35),
        BLACK,
        "default curve fills the bulge"
    );
    assert_eq!(
        pixel(&default, 50, 70),
        BLACK,
        "default fills below the chord"
    );

    for page_index in [1, 2] {
        let coarse = render("flatness.pdf", page_index);
        clean(&coarse);
        // Flatness 100 flattens the curve to its chord: at x = 50.5 the chord
        // is y ≈ 49.5, so y ≈ 64.5 above it is empty while y ≈ 29.5 is filled.
        assert_eq!(
            pixel(&coarse, 50, 35),
            WHITE,
            "page {page_index}: coarse flattening leaves the bulge empty"
        );
        assert_eq!(
            pixel(&coarse, 50, 70),
            BLACK,
            "page {page_index}: the chord still fills below it"
        );
    }
}
