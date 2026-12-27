//! Rendering tests for annotations authored on `DocumentBuilder`.

use pdf2::{Document, DocumentBuilder, Rect};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn build_pdf() -> Vec<u8> {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 320.0, 320.0), Vec::new());
    builder
        .add_uri_link_annotation(0, Rect::new(10.0, 10.0, 100.0, 30.0), "https://example.com")
        .expect("uri link");
    builder
        .add_highlight_annotation(
            0,
            Rect::new(10.0, 250.0, 80.0, 280.0),
            [1.0, 0.0, 0.0],
            Some("highlight"),
        )
        .expect("highlight");
    builder
        .add_square_annotation(
            0,
            Rect::new(230.0, 190.0, 290.0, 230.0),
            [0.0, 0.0, 1.0],
            None,
            2.0,
        )
        .expect("square");
    builder
        .add_circle_annotation(
            0,
            Rect::new(10.0, 120.0, 80.0, 180.0),
            [0.0, 1.0, 0.0],
            Some([1.0, 1.0, 0.0]),
            2.0,
        )
        .expect("circle");
    builder.save().expect("save")
}

fn render(bytes: &[u8]) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn has_ink_in(rendered: &RenderedPage, rect: Rect, page_height: f64) -> bool {
    let x0 = rect.x0.floor().max(0.0) as u32;
    let x1 = rect.x1.ceil().min(rendered.canvas.width() as f64) as u32;
    let y0 = (page_height - rect.y1).floor().max(0.0) as u32;
    let y1 = (page_height - rect.y0)
        .ceil()
        .min(rendered.canvas.height() as f64) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            if let Some(pixel) = rendered.canvas.pixel(x, y)
                && pixel != [255, 255, 255, 255]
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn builder_authored_annotations_paint_inside_their_rectangles() {
    let rendered = render(&build_pdf());
    assert_eq!(
        rendered.report.unsupported_total(),
        0,
        "generated appearances use only supported operators: {}",
        rendered.report
    );
    for (name, rect) in [
        ("highlight", Rect::new(10.0, 250.0, 80.0, 280.0)),
        ("square", Rect::new(230.0, 190.0, 290.0, 230.0)),
        ("circle", Rect::new(10.0, 120.0, 80.0, 180.0)),
    ] {
        assert!(has_ink_in(&rendered, rect, 320.0), "{name} drew no ink");
    }
    assert!(
        !has_ink_in(&rendered, Rect::new(0.0, 0.0, 320.0, 100.0), 320.0),
        "blank area stayed blank (links carry no painted appearance)"
    );
}
