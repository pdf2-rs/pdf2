//! Exact checks for the wave-10 rendering additions: `/Lab` images with the
//! Table 90 default /Decode (8.6.5.5, 8.9.5.2), negative tiling-pattern steps
//! (Table 73), odd dash arrays repeated once (8.4.3.6), `/W2`/`/DW2` vertical
//! advances (9.7.4.3) and single-byte code-32 word spacing in a composite
//! font's embedded CMap (9.3.3).

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{
    RenderOptions, RenderedPage, TracedPage, render_page_number, render_page_number_traced,
};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn open(name: &str) -> Document {
    let bytes = std::fs::read(repo(&format!("tests/fixtures/{name}"))).expect("fixture");
    Document::open(bytes).expect("open")
}

fn render(name: &str, page: usize) -> RenderedPage {
    render_page_number(&open(name), page, &RenderOptions::default()).expect("render")
}

fn traced(name: &str, page: usize) -> TracedPage {
    render_page_number_traced(&open(name), page, &RenderOptions::default()).expect("render")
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

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

#[test]
fn lab_images_use_lab_defaults_and_decode() {
    let rendered = render("lab-image.pdf", 0);
    clean(&rendered);
    // Default /Decode for /Lab is [0 100 amin amax bmin bmax] (Table 90).
    // Sample [255 128 128] -> L=100, a=0, b=0 (white); [0 128 128] -> black;
    // [128 128 128] -> L=50.196, a=b=0 -> sRGB 119.
    assert_eq!(pixel(&rendered, 30, 150), [255, 255, 255, 255], "Lab white");
    assert_eq!(pixel(&rendered, 50, 150), BLACK, "Lab black");
    assert_eq!(
        pixel(&rendered, 70, 150),
        [119, 119, 119, 255],
        "Lab mid grey"
    );
    // The explicit /Decode [100 0 ...] reverses L: sample 255 is black and
    // sample 0 is white.
    assert_eq!(pixel(&rendered, 125, 150), BLACK, "reversed L sample 255");
    assert_eq!(
        pixel(&rendered, 155, 150),
        [255, 255, 255, 255],
        "reversed L sample 0"
    );

    let bad = render("lab-image.pdf", 1);
    assert_eq!(bad.report.to_string(), "Do×1", "{}", bad.report);
    assert!(bad.canvas.is_blank(), "a malformed /Lab paints nothing");
}

#[test]
fn negative_tiling_steps_paint_their_reversed_lattice() {
    let rendered = render("tiling-negative.pdf", 0);
    clean(&rendered);
    // Cells at multiples of -10 paint their left half black, so the 20..60
    // fill carries bars at x 20..25, 30..35, 40..45, 50..55.
    for y in [150_u32, 160] {
        assert_eq!(pixel(&rendered, 22, y), BLACK, "bar 20..25 at y={y}");
        assert_eq!(pixel(&rendered, 27, y), WHITE, "gap 25..30 at y={y}");
        assert_eq!(pixel(&rendered, 32, y), BLACK, "bar 30..35 at y={y}");
        assert_eq!(pixel(&rendered, 37, y), WHITE, "gap 35..40 at y={y}");
    }
    // A zero step is still refused and reported rather than divided.
    let zero = render("tiling-negative.pdf", 1);
    assert_eq!(
        zero.report.to_string(),
        "pattern×1",
        "zero step is reported: {}",
        zero.report
    );
}

#[test]
fn odd_dash_arrays_repeat_the_whole_array_once() {
    let rendered = render("odd-dash.pdf", 0);
    clean(&rendered);
    // [5] -> [5 5]: 5 on, 5 off from x = 20 at y user 120 (device row 80).
    assert_eq!(pixel(&rendered, 22, 80), BLACK, "dash 0..5");
    assert_eq!(pixel(&rendered, 27, 80), WHITE, "gap 5..10");
    assert_eq!(pixel(&rendered, 32, 80), BLACK, "dash 10..15");
    assert_eq!(pixel(&rendered, 37, 80), WHITE, "gap 15..20");

    // [6 2 4] -> [6 2 4 6 2 4], not [6 2 4 6]: on 0..6, off 6..8, on 8..12,
    // off 12..18, on 18..20, off 20..24, then repeat. y user 80 is device 120.
    let probes = [
        (22, BLACK, "on 0..6"),
        (27, WHITE, "off 6..8"),
        (30, BLACK, "on 8..12"),
        (34, WHITE, "off 12..18"),
        (38, BLACK, "on 18..20"),
        (40, WHITE, "off 20..24"),
        (44, BLACK, "next cycle on 24..30"),
    ];
    for (x, expected, why) in probes {
        assert_eq!(pixel(&rendered, x, 120), expected, "{why}");
    }
}

#[test]
fn vertical_writing_advances_by_w2_and_dw2() {
    let rendered = traced("vertical-w2.pdf", 0);
    clean(&rendered.page);
    assert_eq!(rendered.glyphs.len(), 3, "three glyphs drawn");
    let (a, b, c) = (
        &rendered.glyphs[0],
        &rendered.glyphs[1],
        &rendered.glyphs[2],
    );
    assert!((a.x - 40.0).abs() < 0.5, "starts at x=40: {}", a.x);
    assert!((b.x - 40.0).abs() < 0.5, "same column: {}", b.x);
    assert!((c.x - 40.0).abs() < 0.5, "same column: {}", c.x);
    assert!(
        (a.y - b.y - 120.0).abs() < 0.5,
        "CID 1 advances by /DW2's -1200 (120 pt), not /W's 60: {:?}",
        (a.y, b.y)
    );
    assert!(
        (b.y - c.y - 150.0).abs() < 0.5,
        "CID 2 advances by /W2's -1500 (150 pt): {:?}",
        (b.y, c.y)
    );

    // The hostile W2 range over billions of CIDs stays compact; CID 1 uses
    // /DW2 -700 and CID 2 its /W2 -1400.
    let hostile = traced("vertical-w2.pdf", 1);
    clean(&hostile.page);
    assert_eq!(hostile.glyphs.len(), 3);
    let (a, b, c) = (&hostile.glyphs[0], &hostile.glyphs[1], &hostile.glyphs[2]);
    assert!(
        (a.y - b.y - 70.0).abs() < 0.5,
        "CID 1 takes /DW2 -700: {:?}",
        (a.y, b.y)
    );
    assert!(
        (b.y - c.y - 140.0).abs() < 0.5,
        "CID 2 takes /W2 -1400: {:?}",
        (b.y, c.y)
    );
}

#[test]
fn composite_word_spacing_applies_only_to_single_byte_code_32() {
    let rendered = traced("composite-word-spacing.pdf", 0);
    clean(&rendered.page);
    assert_eq!(rendered.glyphs.len(), 6, "three codes on each line");
    let line1 = &rendered.glyphs[0..3];
    let line2 = &rendered.glyphs[3..6];
    let xs = |line: &[pdf2_render::GlyphBox]| line.iter().map(|g| g.x).collect::<Vec<_>>();
    // Line 1: CID 2 width 50 pt, then single-byte 0x20 is CID 1 width 30 pt
    // plus Tw 20 = 50 pt; the third glyph starts at 140.
    assert!((xs(line1)[0] - 40.0).abs() < 0.5);
    assert!((xs(line1)[1] - 90.0).abs() < 0.5);
    assert!(
        (xs(line1)[2] - 140.0).abs() < 0.5,
        "word spacing added: {:?}",
        xs(line1)
    );
    // Line 2: two-byte <8120> has 0x20 as its second byte and gets no Tw; its
    // 50 pt advance leaves the third glyph at 140, not 160.
    assert!((xs(line2)[0] - 40.0).abs() < 0.5);
    assert!((xs(line2)[1] - 90.0).abs() < 0.5);
    assert!(
        (xs(line2)[2] - 140.0).abs() < 0.5,
        "no word spacing inside a two-byte code: {:?}",
        xs(line2)
    );
}
