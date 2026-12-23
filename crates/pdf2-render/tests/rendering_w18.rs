//! Wave-18 rendering conformance: `/ImageMask`-declared stream masks, indirect
//! tiling-pattern resources and an indirect `/ExtGState /Font` size.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn fixture(name: &str) -> Vec<u8> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn render(name: &str) -> RenderedPage {
    let document = Document::open(fixture(name)).expect("open fixture");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

#[test]
fn a_stream_mask_declared_image_mask_hides_its_zero_samples() {
    // 8.9.6.3: a /Mask stream may be an /ImageMask with no /ColorSpace. Its
    // top-left stencil sample is 0 (hide), the other three are 1 (show red).
    let rendered = render("mask-imagemask.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the masked image draws: {}",
        rendered.report
    );
    assert_eq!(pixel(&rendered, 5, 5), [255, 255, 255, 255], "0 hides");
    assert_eq!(pixel(&rendered, 15, 5), [255, 0, 0, 255], "1 shows red");
    assert_eq!(pixel(&rendered, 5, 15), [255, 0, 0, 255]);
    assert_eq!(pixel(&rendered, 15, 15), [255, 0, 0, 255]);
}

#[test]
fn a_tiling_pattern_resolves_indirect_resources() {
    // The cell's `/GS1 gs` sets /ca 0.5, so the blue cell is half covered over
    // the white page; with the indirect /Resources lost it would be solid blue.
    let rendered = render("pattern-indirect-resources.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the pattern draws: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 5, 5),
        [128, 128, 255, 255],
        "the cell's half-alpha blue shows through its indirect resources"
    );
}

#[test]
fn an_extgstate_font_size_resolves_an_indirect_number() {
    // Table 58's /Font [font size]: the size element is object 7 (24). The old
    // reader rejected the array as having no numeric size, so no glyph drew.
    let rendered = render("extgstate-font-indirect.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the font applies: {}",
        rendered.report
    );
    let ink = (0..rendered.canvas.height())
        .flat_map(|y| (0..rendered.canvas.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| pixel(&rendered, x, y) != [255, 255, 255, 255])
        .count();
    assert!(ink > 20, "the 24 pt glyph painted ink: {ink} pixels");
}
