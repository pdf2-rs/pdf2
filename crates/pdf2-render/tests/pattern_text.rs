//! Pattern-painted embedded-font text, checked by page-space arithmetic.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn render(page: usize) -> RenderedPage {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pattern-text.pdf");
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("{}: {error}; run `cargo fixtures`", path.display()));
    let document = Document::open(bytes).expect("open pattern text fixture");
    render_page_number(&document, page, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

fn clean(rendered: &RenderedPage) {
    assert_eq!(
        rendered.report.unsupported_total(),
        0,
        "unexpected report: {}",
        rendered.report
    );
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn axial(x: u32, from: [u8; 3], to: [u8; 3]) -> [u8; 4] {
    let t = (f64::from(x) + 0.5) / 240.0;
    let channel = |index: usize| {
        (f64::from(from[index]) + (f64::from(to[index]) - f64::from(from[index])) * t).round() as u8
    };
    [channel(0), channel(1), channel(2), 255]
}

fn assert_close(actual: [u8; 4], expected: [u8; 4], context: &str) {
    for channel in 0..4 {
        let difference = i16::from(actual[channel]) - i16::from(expected[channel]);
        assert!(
            difference.abs() <= 2,
            "{context}: channel {channel}: got {actual:?}, expected {expected:?}"
        );
    }
}

#[test]
fn constant_patterns_are_byte_identical_to_solid_fill_and_stroke() {
    for (pattern_page, solid_page) in [(0, 1), (2, 3), (15, 16)] {
        let pattern = render(pattern_page);
        let solid = render(solid_page);
        clean(&pattern);
        clean(&solid);
        assert_eq!(
            pattern.canvas.pixels(),
            solid.canvas.pixels(),
            "constant pattern page {pattern_page} differs from solid page {solid_page}"
        );
    }
}

#[test]
fn gradient_colour_is_anti_aliased_and_anchored_to_user_space() {
    let rendered = render(4);
    clean(&rendered);
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    // The same A is shown at x=20.25 and x=140.25. Its top-bar interiors are
    // full coverage, so these colours depend on page x, not the text matrix.
    assert_close(pixel(&rendered, 40, 75), axial(40, red, blue), "first A");
    assert_close(
        pixel(&rendered, 160, 75),
        axial(160, red, blue),
        "translated A",
    );
    assert!(pixel(&rendered, 40, 75)[0] > pixel(&rendered, 40, 75)[2]);
    assert!(pixel(&rendered, 160, 75)[2] > pixel(&rendered, 160, 75)[0]);

    // The top bar starts at x=35.25. Pixel 35 therefore has 3/4 horizontal
    // coverage: a binary clip would be fully painted, and no ink would be white.
    let edge = pixel(&rendered, 35, 75);
    assert!(
        edge[1] > 16 && edge[1] < 240,
        "fractional glyph edge was not anti-aliased: {edge:?}"
    );
}

#[test]
fn tiling_repeats_across_glyphs_in_one_text_run() {
    let rendered = render(5);
    clean(&rendered);
    // A and B are 60 units apart, exactly three 20-unit cells. These pairs
    // have the same phase in the page-space lattice and lie in both top bars.
    for x in [40, 100] {
        assert_eq!(pixel(&rendered, x, 75), [255, 0, 0, 255], "red at {x}");
    }
    for x in [50, 110] {
        assert_eq!(pixel(&rendered, x, 75), [0, 0, 255, 255], "blue at {x}");
    }
}

#[test]
fn pattern_stroke_and_fill_plus_stroke_keep_independent_paints() {
    let stroke = render(6);
    clean(&stroke);
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    // Row 69 is wholly inside the two-unit stroke above the top bar at 69.75.
    assert_close(
        pixel(&stroke, 40, 69),
        axial(40, red, blue),
        "pattern stroke",
    );
    assert_eq!(
        pixel(&stroke, 40, 75),
        [255, 255, 255, 255],
        "stroke-only text leaves its interior empty"
    );

    let both = render(7);
    clean(&both);
    let green = [0, 255, 0];
    assert_close(
        pixel(&both, 40, 69),
        axial(40, green, blue),
        "independent stroke pattern",
    );
    assert_close(
        pixel(&both, 40, 75),
        axial(40, red, blue),
        "independent fill pattern",
    );
}

#[test]
fn fractional_edge_overlap_composites_in_original_order() {
    // The glyphs have a 0.027-unit geometric gap, but pixel (75, 84) receives
    // coverage bytes 192 and 56 from their fractional edges. ColorDodge over
    // the 0.25-gray backdrop is order-dependent: max paints 145 once, while
    // correct source-over produces 169 then 200 in these orders.
    let original = render(10);
    let original_reference = render(11);
    let reversed = render(12);
    let reversed_reference = render(13);
    for rendered in [
        &original,
        &original_reference,
        &reversed,
        &reversed_reference,
    ] {
        clean(rendered);
    }
    assert_eq!(original.canvas.pixels(), original_reference.canvas.pixels());
    assert_eq!(reversed.canvas.pixels(), reversed_reference.canvas.pixels());
    assert_eq!(pixel(&original, 75, 84), [169, 169, 169, 255]);
    assert_eq!(pixel(&original_reference, 75, 84), [169, 169, 169, 255]);
    assert_eq!(pixel(&reversed, 75, 84), [200, 200, 200, 255]);
    assert_eq!(pixel(&reversed_reference, 75, 84), [200, 200, 200, 255]);
    assert_ne!(pixel(&original, 75, 84), pixel(&reversed, 75, 84));
}

#[test]
fn wide_sparse_glyphs_split_before_the_union_tile_budget() {
    // Each small glyph fits the 4096-cell per-fill lattice. Their widely
    // separated union does not, so the run must split rather than report and
    // suppress both glyphs. The middle of the empty union must remain white.
    let rendered = render(14);
    clean(&rendered);
    assert_eq!(pixel(&rendered, 25, 67), [255, 0, 0, 255]);
    assert_eq!(pixel(&rendered, 505, 67), [255, 0, 0, 255]);
    assert_eq!(pixel(&rendered, 250, 67), [255, 255, 255, 255]);
}

#[cfg(feature = "icc-default-cmyk")]
#[test]
fn device_cmyk_pattern_uses_the_managed_profile() {
    let pattern = render(15);
    let solid = render(16);
    clean(&pattern);
    clean(&solid);
    assert_eq!(pattern.canvas.pixels(), solid.canvas.pixels());
    let naive = pdf2_render::Color::from_cmyk(0.1, 0.2, 0.3, 0.4).to_bytes();
    assert_ne!(
        pixel(&pattern, 40, 75),
        [naive[0], naive[1], naive[2], 255],
        "the DeviceCMYK control must detect the enabled profile"
    );
}

#[test]
fn pattern_spaces_without_a_named_pattern_paint_no_ink() {
    for page in [8, 9] {
        let rendered = render(page);
        assert!(
            rendered.canvas.is_blank(),
            "page {page} painted stale black"
        );
        assert_eq!(
            rendered.report.to_string(),
            "drew-nothing×1",
            "page {page} should report its intentionally empty paint"
        );
    }
}
