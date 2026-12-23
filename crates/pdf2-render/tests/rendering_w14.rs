//! Exact checks for the wave-14 rendering additions: `/FontFile3 /OpenType`
//! TrueType programs (simple and CID), optional-content `/Usage` view state,
//! Type 1 `seac` glyph-space displacements, and JPX `/SMaskInData`.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn open(name: &str) -> Document {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    Document::open(bytes).expect("open fixture")
}

fn render(name: &str, page: usize) -> RenderedPage {
    let document = open(name);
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

fn ink(rendered: &RenderedPage) -> usize {
    rendered
        .canvas
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| **pixel != [255, 255, 255, 255])
        .count()
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

#[test]
fn opentype_truetype_programs_draw_simple_and_cid_fonts() {
    for page in [0, 1] {
        let rendered = render("opentype-truetype.pdf", page);
        clean(&rendered);
        assert!(
            ink(&rendered) > 800,
            "page {page}: OpenType TrueType outlines draw, ink = {}",
            ink(&rendered)
        );
    }
}

#[test]
fn optional_content_usage_view_off_hides_groups_and_annotations() {
    let document = open("oc-usage.pdf");
    let content = document.optional_content().expect("read").expect("content");
    let visible = |name: &str| {
        content
            .groups
            .iter()
            .find(|group| group.name.as_deref() == Some(name))
            .is_some_and(|group| group.visible_by_default)
    };
    assert!(!visible("ViewOff"), "Usage View OFF hides a /D /ON group");
    assert!(!visible("ConfigOff"), "a /D /OFF group stays hidden");
    assert!(visible("ViewOn"), "Usage View ON with /D /ON stays visible");

    let page = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    clean(&page);
    // Five squares: A (ViewOff), B (ConfigOff), C (ViewOn), D (direct OCMD
    // ViewOff), E (direct OCG ViewOff). Only C (blue) is visible.
    assert_eq!(pixel(&page, 20, 30), WHITE, "A ViewOff hidden");
    assert_eq!(pixel(&page, 50, 30), WHITE, "B ConfigOff hidden");
    assert_eq!(pixel(&page, 80, 30), BLUE, "C ViewOn visible");
    assert_eq!(pixel(&page, 110, 30), WHITE, "D OCMD ViewOff hidden");
    assert_eq!(pixel(&page, 140, 30), WHITE, "E direct OCG ViewOff hidden");
    // The annotation's /OC names the direct OCMD with Usage View OFF.
    assert_eq!(pixel(&page, 20, 10), WHITE, "annotation hidden by Usage");
}

#[test]
fn type1_seac_accent_offsets_are_glyph_space() {
    let page = render("type1-seac.pdf", 0);
    clean(&page);
    // Base A box: page x/y 20..50 -> device rows 150..180. Accent grave box:
    // glyph 0..100 shifted by adx 100, ady 500 glyph units = +10, +50 pt, so
    // page x 30..40, y 70..80 -> device rows 120..130.
    assert_eq!(pixel(&page, 35, 165), BLACK, "base glyph");
    assert_eq!(pixel(&page, 35, 125), BLACK, "accent at the scaled offset");
    assert_eq!(pixel(&page, 35, 140), WHITE, "gap between base and accent");
}

#[cfg(feature = "jpx")]
#[test]
fn jpx_alpha_uses_smask_in_data_straight_and_premultiplied() {
    let page = render("jpx-alpha.pdf", 0);
    clean(&page);
    let close = |got: [u8; 4], want: [u8; 4], what: &str| {
        for channel in 0..3 {
            assert!(
                (i32::from(got[channel]) - i32::from(want[channel])).abs() <= 5,
                "{what}: got {got:?}, want {want:?}"
            );
        }
        assert_eq!(got[3], 255, "{what}: opaque output");
    };
    // Source pixel (0, 128, 0, alpha 128) over white.
    let straight = pixel(&page, 10, 10);
    close(
        straight,
        [127, 191, 127, 255],
        "SMaskInData 1 straight alpha",
    );
    // The same pixel with SMaskInData 2 is un-premultiplied: green becomes 255.
    let premultiplied = pixel(&page, 50, 10);
    close(
        premultiplied,
        [127, 255, 127, 255],
        "SMaskInData 2 premultiplied alpha",
    );
    assert_eq!(pixel(&page, 30, 10), [255, 0, 0, 255], "opaque red pixel");
    assert_eq!(pixel(&page, 70, 10), [255, 0, 0, 255], "opaque red pixel");
}
