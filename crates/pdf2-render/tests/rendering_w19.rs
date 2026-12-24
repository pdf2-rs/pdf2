//! Wave-19 rendering conformance: a `/CropBox` that extends past its
//! `/MediaBox` is clamped to the media box (14.11.2, Table 30).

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

#[test]
fn a_crop_box_beyond_the_media_box_is_clamped_to_it() {
    // The page is 200x200 with a CropBox of [-50 -50 300 300]; the rendered
    // raster is the media box, not the larger crop box.
    let rendered = render("cropbox-clamped.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the page draws: {}",
        rendered.report
    );
    assert_eq!(rendered.canvas.width(), 200);
    assert_eq!(rendered.canvas.height(), 200);
    assert_eq!(
        rendered.canvas.pixel(100, 100).expect("centre"),
        [255, 0, 0, 255]
    );
    assert_eq!(
        rendered.canvas.pixel(0, 0).expect("corner"),
        [255, 0, 0, 255]
    );
}
