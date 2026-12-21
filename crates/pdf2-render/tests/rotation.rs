//! Page rotation (`7.7.3.3`): `/Rotate 270` turns the page the other quarter.
//!
//! `tests/fixtures/rotate-270.pdf` is `/MediaBox [50 60 350 160]` with
//! `/Rotate 270`, so the canvas is 100×300. Clockwise 270° is counterclockwise
//! 90°, mapping user `(x, y)` to device `(y1 − y, x1 − x)`: the red band along
//! user x 50..150 fills the bottom of the raster and the blue band at x
//! 250..350 the top. A vertical mirror swaps them, which is what the renderer
//! did before fixing the 270° base matrix.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn render() -> RenderedPage {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/rotate-270.pdf");
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let document = Document::open(bytes).expect("open fixture");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside the canvas")
}

#[test]
fn rotate_270_turns_the_shifted_page_without_mirroring_it() {
    let rendered = render();
    assert_eq!(
        (rendered.canvas.width(), rendered.canvas.height()),
        (100, 300)
    );
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the page paints cleanly: {}",
        rendered.report
    );
    // Red at user x 50..150 maps to device y 350-x = 200..300 (the bottom band).
    assert_eq!(
        pixel(&rendered, 50, 250),
        [255, 0, 0, 255],
        "red at the bottom"
    );
    assert_eq!(pixel(&rendered, 5, 295), [255, 0, 0, 255], "red corner");
    // Blue at user x 250..350 maps to device y 0..100 (the top band).
    assert_eq!(
        pixel(&rendered, 50, 50),
        [0, 0, 255, 255],
        "blue at the top"
    );
    assert_eq!(pixel(&rendered, 95, 5), [0, 0, 255, 255], "blue corner");
    // The gap between the bands is background; a mirror or stale origin leaks in.
    assert_eq!(pixel(&rendered, 50, 150), [255, 255, 255, 255], "the gap");
    assert_eq!(
        pixel(&rendered, 50, 198),
        [255, 255, 255, 255],
        "just above red"
    );
    assert_eq!(
        pixel(&rendered, 50, 102),
        [255, 255, 255, 255],
        "just below blue"
    );
}
