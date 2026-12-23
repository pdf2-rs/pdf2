//! Wave-17 rendering conformance: indirect `/ExtGState` parameters (`8.4.5`,
//! Table 58) and `/Matte` un-blending on `/DCTDecode` soft masks (`11.6.5.2`).

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn render(name: &str) -> RenderedPage {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    let bytes = std::fs::read(&path).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

#[test]
fn indirect_extgstate_parameters_apply() {
    let rendered = render("extgstate-indirect.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // 50 % red (`/ca` indirect) over white: (255, 128, 128).
    assert_eq!(pixel(&rendered, 30, 70), [255, 128, 128, 255]);
    // The dashed 2 px line (`/D`, `/LW` indirect): x 10..15 is painted,
    // x 15..20 is the gap.
    let painted = pixel(&rendered, 12, 30);
    assert!(
        painted[2] > 180 && painted[0] < 80,
        "painted dash: {painted:?}"
    );
    assert_eq!(pixel(&rendered, 17, 30), [255, 255, 255, 255], "dash gap");
}

#[test]
fn dct_image_matte_is_unblended_before_painting() {
    let rendered = render("dct-matte.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // Stored JPEG sample (128, 0, 0), matte black, alpha 128/255. Unblended
    // source is red; 128/255 red over white is (255, 127, 127).
    let centre = pixel(&rendered, 40, 40);
    for (got, want) in centre.iter().zip([255_u8, 127, 127, 255]) {
        assert!(
            (i32::from(*got) - i32::from(want)).abs() <= 12,
            "the matte was removed before painting: {centre:?}, want ~[255, 127, 127, 255]"
        );
    }
}
