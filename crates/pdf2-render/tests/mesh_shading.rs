//! Mesh shadings (`8.7.4.5.5`–`.8`, `/ShadingType` 4–7).
//!
//! `tests/fixtures/mesh-shading.pdf` is arithmetic like the other shading
//! fixtures: page 1 is a type-4 triangle mesh whose shared edge's midpoint is a
//! 50/50 blend, page 2 a type-5 lattice, pages 3 and 4 a type-6 Coons patch and
//! a type-7 tensor patch whose centres are the average of their four corner
//! colours, and page 5 a truncated stream that must keep the `sh` report.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn render(page: usize) -> RenderedPage {
    let bytes = std::fs::read(repo("tests/fixtures/mesh-shading.pdf")).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, page, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside")
}

fn close(actual: [u8; 4], expected: [u8; 3], tolerance: i32) -> bool {
    (0..3).all(|channel| {
        (i32::from(actual[channel]) - i32::from(expected[channel])).abs() <= tolerance
    })
}

/// The average of four RGB corner colours, per channel.
fn average(corner: [[u8; 3]; 4]) -> [u8; 3] {
    let mut total = [0_u32; 3];
    for colour in corner {
        for (slot, value) in total.iter_mut().zip(colour) {
            *slot += u32::from(value);
        }
    }
    total.map(|value| (value / 4) as u8)
}

#[test]
fn a_type_4_mesh_blends_its_vertices_across_the_shared_edge() {
    let rendered = render(0);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the mesh is painted, not reported: {}",
        rendered.report
    );
    // Triangle 1 is mesh (10, 10) red, (190, 10) green, (10, 190) blue; the
    // page flips y, so device (12, 188) sits just inside the red corner. A
    // vertex pixel is not tested: the raster samples pixel centres, and the
    // centre of the pixel at a vertex is half a pixel outside the triangle.
    assert!(
        close(pixel(&rendered, 12, 188), [255, 0, 0], 8),
        "red corner: {:?}",
        pixel(&rendered, 12, 188)
    );
    // The shared edge runs mesh (190, 10)–(10, 190), i.e. device (190, 190) to
    // (10, 10); its midpoint is half green, half blue.
    let midpoint = pixel(&rendered, 100, 100);
    assert!(
        close(midpoint, [0, 128, 128], 6),
        "half green, half blue on the shared edge: {midpoint:?}"
    );
    // A point inside triangle 1 only: device (60, 180) is 2/3 of the way from
    // the red corner toward the green–blue edge, so the Gouraud blend is
    // (170, 72, 13) — red dominant, with the green and blue vertices pulling
    // the other channels up. The arithmetic, not a screenshot, is the proof.
    assert!(
        close(pixel(&rendered, 60, 180), [170, 72, 13], 3),
        "Gouraud blend near the red corner: {:?}",
        pixel(&rendered, 60, 180)
    );
}

#[test]
fn a_type_5_lattice_paints_its_grid() {
    let rendered = render(1);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the lattice is painted: {}",
        rendered.report
    );
    // The centre vertex is green (mesh (100, 100) = device (100, 100)).
    assert!(
        close(pixel(&rendered, 100, 100), [0, 255, 0], 3),
        "green centre: {:?}",
        pixel(&rendered, 100, 100)
    );
    // The top-left vertex is red (mesh (10, 190) = device (10, 10)); a pixel
    // just inside it, since a vertex pixel's centre is half a pixel outside.
    assert!(
        close(pixel(&rendered, 12, 12), [255, 0, 0], 8),
        "red top-left: {:?}",
        pixel(&rendered, 12, 12)
    );
    // The bottom-right vertex is yellow (mesh (190, 10) = device (190, 190)).
    assert!(
        close(pixel(&rendered, 188, 188), [255, 255, 0], 8),
        "yellow bottom-right: {:?}",
        pixel(&rendered, 188, 188)
    );
}

#[test]
fn a_type_6_patch_blends_its_four_corners() {
    let rendered = render(2);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the Coons patch is painted: {}",
        rendered.report
    );
    // The four corners are red, green, blue and yellow; the centre is their
    // average within the 4x4 subdivision's tolerance.
    let centre = pixel(&rendered, 100, 100);
    let expected = average([[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]]);
    assert!(
        close(centre, expected, 24),
        "centre near the corner average {expected:?}: {centre:?}"
    );
}

#[test]
fn a_type_7_patch_blends_its_four_corners() {
    let rendered = render(3);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the tensor patch is painted: {}",
        rendered.report
    );
    let centre = pixel(&rendered, 100, 100);
    let expected = average([[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]]);
    assert!(
        close(centre, expected, 24),
        "centre near the corner average {expected:?}: {centre:?}"
    );
}

#[test]
fn a_truncated_mesh_keeps_the_sh_report() {
    let rendered = render(4);
    assert!(
        rendered.report.to_string().contains("sh"),
        "a truncated stream is reported, not painted: {}",
        rendered.report
    );
    // Nothing was painted: the canvas is still the background.
    assert!(
        rendered.canvas.is_blank(),
        "a malformed mesh paints nothing"
    );
}
