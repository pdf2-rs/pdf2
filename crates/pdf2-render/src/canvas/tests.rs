use super::{Canvas, ClipMask, Color};

#[test]
fn a_new_canvas_is_uniformly_filled() {
    let canvas = Canvas::new(3, 2, Color::WHITE);
    assert_eq!(canvas.width(), 3);
    assert_eq!(canvas.height(), 2);
    assert_eq!(canvas.pixels().len(), 3 * 2 * 4);
    for y in 0..2 {
        for x in 0..3 {
            assert_eq!(canvas.pixel(x, y), Some([255, 255, 255, 255]));
        }
    }
    assert_eq!(canvas.pixel(3, 0), None);
}

#[test]
fn blending_mixes_towards_the_source() {
    let mut canvas = Canvas::new(1, 1, Color::WHITE);
    canvas.blend(0, 0, Color::BLACK, 1.0);
    assert_eq!(canvas.pixel(0, 0), Some([0, 0, 0, 255]));
    let mut canvas = Canvas::new(1, 1, Color::BLACK);
    canvas.blend(0, 0, Color::WHITE, 0.5);
    assert_eq!(canvas.pixel(0, 0), Some([128, 128, 128, 255]));
    canvas.blend(0, 0, Color::WHITE, 0.0);
    assert_eq!(canvas.pixel(0, 0), Some([128, 128, 128, 255]));
}

#[test]
fn cmyk_conversion_is_the_naive_one() {
    let red = Color::from_cmyk(0.0, 1.0, 1.0, 0.0);
    assert_eq!(red.to_bytes(), [255, 0, 0]);
    assert_eq!(Color::from_cmyk(0.0, 0.0, 0.0, 1.0).to_bytes(), [0, 0, 0]);
}

#[test]
fn clip_masks_intersect() {
    let mut mask = ClipMask::all(4, 2);
    assert_eq!(mask.count(), 8);
    mask.set(1, 1, false);
    assert!(!mask.contains(1, 1));
    let mut other = ClipMask::all(4, 2);
    other.set(0, 0, false);
    mask.intersect(&other);
    assert!(!mask.contains(0, 0));
    assert!(mask.contains(2, 0));
    assert_eq!(mask.count(), 6);
    assert!(!mask.contains(4, 0));
}

#[test]
fn a_group_canvas_keeps_its_own_alpha() {
    use super::BlendMode;
    let group = Canvas::transparent(2, 2);
    assert_eq!(group.pixel(0, 0), Some([0, 0, 0, 0]));
    let mut group = Canvas::transparent(2, 2);
    group.blend_with(0, 0, Color::rgb(1.0, 0.0, 0.0), 1.0, BlendMode::Normal);
    assert_eq!(group.pixel(0, 0), Some([255, 0, 0, 255]));
    assert_eq!(group.pixel(1, 1), Some([0, 0, 0, 0]));
    let mut page = Canvas::new(2, 2, Color::WHITE);
    page.composite_group(&group, 1.0);
    assert_eq!(page.pixel(0, 0), Some([255, 0, 0, 255]));
    assert_eq!(page.pixel(1, 1), Some([255, 255, 255, 255]));
}

#[test]
fn oversized_canvas_dimensions_are_bounded_not_overflowed() {
    use super::convert::{MAX_CANVAS_BYTES, MAX_CANVAS_DIM};
    let check = |canvas: Canvas| {
        assert!(canvas.width() <= MAX_CANVAS_DIM);
        assert!(canvas.height() <= MAX_CANVAS_DIM);
        assert_eq!(
            canvas.pixels().len(),
            canvas.width() as usize * canvas.height() as usize * 4
        );
        assert!(canvas.pixels().len() <= MAX_CANVAS_BYTES);
    };
    check(Canvas::new(u32::MAX, u32::MAX, Color::WHITE));
    check(Canvas::transparent(u32::MAX, u32::MAX));
    check(Canvas::new(u32::MAX, 10, Color::WHITE));
    let white = Canvas::new(u32::MAX, u32::MAX, Color::WHITE);
    assert_eq!(
        white.pixel(0, 0),
        Some([255, 255, 255, 255]),
        "corner pixel stays in bounds and filled"
    );
    let last = Canvas::transparent(u32::MAX, u32::MAX);
    assert_eq!(
        last.pixel(last.width() - 1, last.height() - 1),
        Some([0, 0, 0, 0])
    );
    assert_eq!(Canvas::new(0, 5, Color::WHITE).pixels().len(), 0);
}

#[test]
fn composite_group_scales_by_the_alpha_it_is_given() {
    use super::BlendMode;
    let mut group = Canvas::transparent(1, 1);
    group.blend_with(0, 0, Color::rgb(1.0, 0.0, 0.0), 1.0, BlendMode::Normal);
    let mut page = Canvas::new(1, 1, Color::WHITE);
    page.composite_group(&group, 0.5);
    assert_eq!(page.pixel(0, 0), Some([255, 128, 128, 255]));
}

#[test]
fn opaque_coverage_rows_write_full_runs_and_keep_partial_pixels() {
    // `paint_coverage_normal` takes a run of fully covered opaque pixels in one
    // pass; a partial pixel inside the row must still get its own blend and a
    // zero pixel must stay untouched.
    let mut canvas = Canvas::new(6, 1, Color::WHITE);
    canvas.touch_row(0);
    let coverage = [0.0, 4.0, 4.0, 2.0, 4.0, 0.0];
    let mut lut = None;
    canvas.paint_coverage_normal(
        0,
        0,
        &coverage,
        [0, 0, 0],
        [0.0, 0.0, 0.0],
        1.0,
        4.0,
        &mut lut,
    );
    assert_eq!(canvas.pixel(0, 0), Some([255, 255, 255, 255]));
    assert_eq!(canvas.pixel(1, 0), Some([0, 0, 0, 255]));
    assert_eq!(canvas.pixel(2, 0), Some([0, 0, 0, 255]));
    assert_eq!(canvas.pixel(3, 0), Some([128, 128, 128, 255]));
    assert_eq!(canvas.pixel(4, 0), Some([0, 0, 0, 255]));
    assert_eq!(canvas.pixel(5, 0), Some([255, 255, 255, 255]));
}

#[test]
fn luminosity_mask_scales_dirty_and_background_rows() {
    use super::BlendMode;
    let mut group = Canvas::new(2, 2, Color::WHITE);
    group.blend_with(0, 0, Color::BLACK, 1.0, BlendMode::Normal);
    let mut mask = ClipMask::all(2, 2);
    mask.multiply_luminosity(&group);
    assert_eq!(mask.alpha(0, 0), 0.0, "the painted black pixel hides");
    assert_eq!(mask.alpha(1, 0), 1.0, "the untouched white pixel shows");
    assert_eq!(
        mask.alpha(0, 1),
        1.0,
        "an untouched row keeps the white backdrop"
    );
}
