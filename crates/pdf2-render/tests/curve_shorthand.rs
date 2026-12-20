//! ISO 32000-2 8.5.2.3: `v` and `y` are cubic curves, not straight lines.

use pdf2::{Document, Rect};
use pdf2_render::{RenderOptions, render_page};

fn render(content: &str) -> Vec<u8> {
    let mut document = Document::new();
    document.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), content);
    let bytes = document.save().expect("save");
    let document = Document::open(bytes).expect("open");
    let page = document.page(0).expect("page");
    render_page(&document, &page, &RenderOptions::default())
        .expect("render")
        .canvas
        .pixels()
        .to_vec()
}

fn ink(pixels: &[u8], region: (u32, u32, u32, u32)) -> usize {
    let (x0, y0, x1, y1) = region;
    let mut count = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let index = ((y * 200 + x) * 4) as usize;
            if pixels[index..index + 4] != [255, 255, 255, 255] {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn v_draws_the_current_point_cubic() {
    // (10,10) -> control (100,10) -> end (100,100), then close. A straight
    // line to the end point would leave a zero-area triangle.
    let pixels = render("0 0 1 rg 10 10 m 100 10 100 100 v h f");
    assert!(ink(&pixels, (0, 0, 200, 200)) > 500, "v drew no curve");
}

#[test]
fn y_draws_the_end_point_cubic() {
    // (10,10) -> control (10,100) -> end (100,100), then close.
    let pixels = render("0 0 1 rg 10 10 m 10 100 100 100 y h f");
    assert!(ink(&pixels, (0, 0, 200, 200)) > 500, "y drew no curve");
}
