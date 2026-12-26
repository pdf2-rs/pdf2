//! Pixel and geometry coverage for reader-side default annotation appearances.
//! The generated five-page fixture keeps each subtype group spatially isolated.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};
use std::path::{Path, PathBuf};

const WHITE: [u8; 4] = [255, 255, 255, 255];

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn page(index: usize) -> RenderedPage {
    let bytes = std::fs::read(repo("tests/fixtures/annotation-defaults.pdf"))
        .expect("generated annotation-defaults.pdf");
    let document = Document::open(bytes).expect("open fixture");
    let rendered = render_page_number(&document, index, &RenderOptions::default())
        .expect("render annotation page");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "page {}: {}",
        index + 1,
        rendered.report
    );
    rendered
}

/// Sample the 300×200 fixture in PDF coordinates (the raster y axis is flipped).
fn pdf_pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered
        .canvas
        .pixel(x, 199 - y)
        .expect("inside the 300×200 page")
}

fn region(rendered: &RenderedPage, rect: [u32; 4]) -> Vec<[u8; 4]> {
    let [x0, y0, x1, y1] = rect;
    let mut pixels = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            pixels.push(pdf_pixel(rendered, x, y));
        }
    }
    pixels
}

fn region_matches(
    rendered: &RenderedPage,
    rect: [u32; 4],
    predicate: impl Fn([u8; 4]) -> bool,
) -> bool {
    region(rendered, rect).into_iter().any(predicate)
}

fn assert_white(rendered: &RenderedPage, rect: [u32; 4]) {
    assert!(
        region(rendered, rect).iter().all(|pixel| *pixel == WHITE),
        "expected white PDF region {rect:?}"
    );
}

fn red(pixel: [u8; 4]) -> bool {
    let [r, g, b, _] = pixel.map(u16::from);
    r > 160 && r > g + 40 && r > b + 40
}

fn green(pixel: [u8; 4]) -> bool {
    let [r, g, b, _] = pixel.map(u16::from);
    g > 60 && g > r + 40 && g > b + 40
}

fn blue(pixel: [u8; 4]) -> bool {
    let [r, g, b, _] = pixel.map(u16::from);
    b > 160 && b > r + 40 && b > g + 40
}

fn dark(pixel: [u8; 4]) -> bool {
    pixel[..3].iter().all(|component| *component < 100)
}

fn pink(pixel: [u8; 4]) -> bool {
    let [r, g, b, _] = pixel.map(u16::from);
    r > 240 && (120..210).contains(&g) && (120..210).contains(&b) && r > g + 40
}

fn gray(pixel: [u8; 4]) -> bool {
    pixel[0] == pixel[1] && pixel[1] == pixel[2] && pixel[0] < 240
}

#[test]
fn circle_interior_fill_border_styles_and_zero_width_fill() {
    let rendered = page(0);
    assert_eq!(pdf_pixel(&rendered, 35, 145), WHITE, "open circle centre");
    assert_eq!(pdf_pixel(&rendered, 12, 122), WHITE, "outside ellipse");
    assert!(region_matches(&rendered, [10, 140, 15, 150], red));

    for x in [95, 155, 215] {
        assert!(blue(pdf_pixel(&rendered, x, 145)), "fill at {x}");
    }
    let solid = region(&rendered, [70, 120, 120, 170]);
    let beveled = region(&rendered, [130, 120, 180, 170]);
    let inset = region(&rendered, [190, 120, 240, 170]);
    assert_ne!(solid, beveled, "/BS /B must not collapse to solid");
    assert_ne!(solid, inset, "/BS /I must not collapse to solid");
    assert_ne!(beveled, inset, "bevel and inset need distinct edges");

    assert!(green(pdf_pixel(&rendered, 95, 95)));
    assert!(
        !region_matches(&rendered, [70, 80, 120, 110], red),
        "zero-width /C stroke must not paint over /IC"
    );
}

#[test]
fn bs_and_border_dashes_rounded_corners_and_explicit_ap() {
    let rendered = page(0);
    // Legacy /Border [0 0 2 [6 4]] starts at /L's first point.
    assert!(region_matches(&rendered, [21, 44, 25, 46], dark));
    assert_white(&rendered, [27, 44, 29, 46]);
    assert!(region_matches(&rendered, [31, 44, 35, 46], dark));

    // /BS /D [4 3] starts at the inset rectangle's bottom-left corner.
    assert!(region_matches(&rendered, [251, 120, 255, 123], red));
    assert_white(&rendered, [256, 120, 258, 123]);
    assert!(region_matches(&rendered, [259, 120, 262, 123], red));

    assert!(blue(pdf_pixel(&rendered, 240, 45)), "rounded square /IC");
    assert_eq!(
        pdf_pixel(&rendered, 201, 21),
        WHITE,
        "the rounded corner cuts away the square corner"
    );
    assert!(blue(pdf_pixel(&rendered, 155, 45)), "explicit blue /AP");
    assert!(
        !region_matches(&rendered, [130, 20, 180, 70], red),
        "the default red circle must not be added to explicit /AP"
    );
}

#[test]
fn polygon_polyline_and_ink_use_page_space_geometry() {
    let rendered = page(1);
    assert!(blue(pdf_pixel(&rendered, 55, 155)), "polygon /IC");
    assert!(region_matches(&rendered, [130, 129, 270, 132], green));
    assert!(region_matches(&rendered, [279, 140, 282, 175], green));
    assert_white(&rendered, [198, 153, 202, 157]);
    assert!(region_matches(&rendered, [120, 30, 280, 90], blue));
    assert!(region_matches(&rendered, [20, 20, 90, 90], blue));
}

#[test]
fn markup_uses_default_and_explicit_quads() {
    let rendered = page(2);
    for x in [50, 140, 240] {
        assert!(pink(pdf_pixel(&rendered, x, 150)), "highlight at {x}");
    }
    assert_eq!(pdf_pixel(&rendered, 95, 150), WHITE, "first quad gap");
    assert_eq!(pdf_pixel(&rendered, 185, 150), WHITE, "second quad gap");

    assert!(region_matches(&rendered, [15, 80, 85, 84], blue));
    assert!(region_matches(&rendered, [115, 93, 185, 107], green));
    assert!(region_matches(&rendered, [205, 80, 285, 95], red));
    assert!(region_matches(&rendered, [20, 30, 80, 34], dark));
    assert!(region_matches(&rendered, [120, 30, 180, 34], dark));
    assert_white(&rendered, [85, 30, 115, 34]);
}

#[test]
fn icons_paint_but_excluded_and_hidden_annotations_do_not() {
    let rendered = page(3);
    for rect in [
        [10, 130, 50, 170],
        [60, 130, 100, 170],
        [110, 130, 150, 170],
    ] {
        assert!(
            region_matches(&rendered, rect, |pixel| pixel != WHITE),
            "icon region {rect:?} did not paint"
        );
    }
    assert_white(&rendered, [170, 130, 290, 170]);
    assert_white(&rendered, [10, 70, 260, 110]);
}

#[test]
fn default_gray_cmyk_and_indirect_reads() {
    let rendered = page(4);
    assert_eq!(pdf_pixel(&rendered, 35, 145), WHITE);
    assert!(region_matches(&rendered, [10, 120, 60, 170], dark));
    assert_eq!(pdf_pixel(&rendered, 95, 145), WHITE);
    assert!(region_matches(&rendered, [70, 120, 120, 170], gray));
    assert!(red(pdf_pixel(&rendered, 155, 145)), "DeviceCMYK /IC");
    assert!(
        blue(pdf_pixel(&rendered, 240, 145)),
        "indirect /Vertices, /C, /IC and /BS"
    );
}

#[test]
fn unusable_n_falls_back_but_an_explicit_state_miss_does_not() {
    let rendered = page(4);
    assert_eq!(pdf_pixel(&rendered, 35, 45), WHITE, "default circle centre");
    assert!(
        region_matches(&rendered, [10, 20, 60, 70], red),
        "/AP << >> permits the default circle"
    );
    assert!(
        blue(pdf_pixel(&rendered, 95, 45)),
        "a null /N permits the default Square /IC"
    );
    assert!(
        blue(pdf_pixel(&rendered, 205, 45)),
        "an empty /N state dictionary permits the default Square /IC"
    );
    assert_white(&rendered, [130, 20, 170, 70]);
}
