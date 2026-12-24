//! `h` leaves the current point at the start of the subpath (8.5.2.1).
//!
//! A segment after `h` (or after `re`, which closes a subpath) starts a new
//! subpath at that point rather than extending the closed one from its last
//! point.

use pdf2::{Document, Rect};
use pdf2_render::{RenderOptions, render_page};

fn render(content: &str) -> Vec<u8> {
    let mut document = Document::new();
    document.add_page(Rect::new(0.0, 0.0, 300.0, 300.0), content);
    let bytes = document.save().expect("save");
    let document = Document::open(bytes).expect("open");
    let page = document.page(0).expect("page");
    render_page(&document, &page, &RenderOptions::default())
        .expect("render")
        .canvas
        .pixels()
        .to_vec()
}

fn assert_same(implied: &[u8], explicit: &[u8], what: &str) {
    assert_eq!(implied.len(), explicit.len());
    let Some(index) = implied
        .iter()
        .zip(explicit)
        .position(|(left, right)| left != right)
    else {
        return;
    };
    let pixel = index / 4;
    panic!(
        "{what}: pixel ({}, {}) is {:?} instead of {:?}",
        pixel % 300,
        pixel / 300,
        &implied[pixel * 4..pixel * 4 + 4],
        &explicit[pixel * 4..pixel * 4 + 4]
    );
}

#[test]
fn a_line_after_h_starts_at_the_subpath_start() {
    let implied =
        render("0 0 0 RG 5 w 20 20 m 100 20 l 100 100 l 20 100 l h 200 200 l 250 200 l S");
    let explicit =
        render("0 0 0 RG 5 w 20 20 m 100 20 l 100 100 l 20 100 l h 20 20 m 200 200 l 250 200 l S");
    assert_same(
        &implied,
        &explicit,
        "the line after h began at the closed subpath's last point",
    );
}

#[test]
fn a_curve_after_h_uses_the_subpath_start_as_current_point() {
    let implied = render("0 0 0 RG 5 w 20 20 m 100 20 l 100 100 l 20 100 l h 150 150 180 100 v S");
    let explicit =
        render("0 0 0 RG 5 w 20 20 m 100 20 l 100 100 l 20 100 l h 20 20 m 150 150 180 100 v S");
    assert_same(
        &implied,
        &explicit,
        "v after h used the closed subpath's last point",
    );
}

#[test]
fn a_line_after_re_starts_at_the_rectangle_origin() {
    let implied = render("0 0 0 RG 5 w 20 20 80 80 re 200 200 l S");
    let explicit = render("0 0 0 RG 5 w 20 20 80 80 re 20 20 m 200 200 l S");
    assert_same(
        &implied,
        &explicit,
        "the line after re did not start at the rectangle origin",
    );
}
