//! Pixel checks for pages authored by `DocumentBuilder::add_image_page`:
//! RGB8 and Gray8 samples draw through the normal image path and JPEG bytes
//! decode through the `dct` feature.

mod common;

use pdf2::{Document, DocumentBuilder, ImageFormat, ImagePage, ObjectId, Rect};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open authored PDF");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("pixel in bounds")
}

const RGB_QUADRANTS: [u8; 12] = [
    255, 0, 0, 0, 255, 0, // top row: red, green
    0, 0, 255, 255, 255, 255, // bottom row: blue, white
];

const GRAY_QUADRANTS: [u8; 4] = [0, 255, 255, 0];

#[test]
fn authored_rgb_image_page_renders_at_its_placement() {
    let mut builder = DocumentBuilder::new();
    builder
        .add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &RGB_QUADRANTS)
                .with_placement(Rect::new(20.0, 20.0, 80.0, 80.0)),
        )
        .expect("RGB page");
    let rendered = render(builder.save().expect("save"));
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "outside is white"
    );
    assert_eq!(pixel(&rendered, 35, 35), [255, 0, 0, 255], "top-left red");
    assert_eq!(
        pixel(&rendered, 65, 35),
        [0, 255, 0, 255],
        "top-right green"
    );
    assert_eq!(
        pixel(&rendered, 35, 65),
        [0, 0, 255, 255],
        "bottom-left blue"
    );
    assert_eq!(
        pixel(&rendered, 65, 65),
        [255, 255, 255, 255],
        "bottom-right white"
    );
}

#[test]
fn authored_gray_image_page_renders_grayscale_samples() {
    let mut builder = DocumentBuilder::new();
    builder
        .add_image_page(
            Rect::new(0.0, 0.0, 40.0, 40.0),
            &ImagePage::new(ImageFormat::Gray8, 2, 2, &GRAY_QUADRANTS),
        )
        .expect("gray page");
    let rendered = render(builder.save().expect("save"));
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(pixel(&rendered, 10, 10), [0, 0, 0, 255], "top-left black");
    assert_eq!(
        pixel(&rendered, 30, 10),
        [255, 255, 255, 255],
        "top-right white"
    );
    assert_eq!(
        pixel(&rendered, 10, 30),
        [255, 255, 255, 255],
        "bottom-left white"
    );
    assert_eq!(
        pixel(&rendered, 30, 30),
        [0, 0, 0, 255],
        "bottom-right black"
    );
}

#[cfg(feature = "dct")]
#[test]
fn authored_jpeg_image_page_renders_through_dct() {
    use common::cmyk_expectations as expected;

    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/cmyk-jpeg.pdf");
    let source = std::fs::read(&fixture).expect("cmyk-jpeg.pdf");
    let source_document = Document::open(&source[..]).expect("open source fixture");
    let jpeg = source_document
        .stream_bytes(ObjectId::new(5, 0))
        .expect("raw CMYK JPEG bytes");
    let mut builder = DocumentBuilder::new();
    builder
        .add_image_page(
            Rect::new(0.0, 0.0, 32.0, 32.0),
            &ImagePage::new(ImageFormat::Jpeg, 16, 16, &jpeg),
        )
        .expect("JPEG page");
    let rendered = render(builder.save().expect("save"));
    assert_eq!(rendered.report.to_string(), "all operators supported");
    let near = |x: u32, y: u32, want: [u8; 3]| {
        let got = pixel(&rendered, x, y);
        let off = (0..3)
            .map(|i| i32::from(got[i]) - i32::from(want[i]))
            .map(i32::abs)
            .max()
            .unwrap_or(0);
        assert!(off <= 8, "at ({x},{y}) got {got:?}, want {want:?} (±8)");
    };
    near(8, 8, expected::WHITE);
    near(24, 8, expected::CYAN);
    near(8, 24, expected::RED);
    near(24, 24, expected::BLACK);
}
