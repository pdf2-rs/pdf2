//! Catmull-Rom magnification of colour-key and soft-masked images.

mod common;

use common::bicubic::{Spec, cache, pdf, render, render_cached};
use pdf2::Document;
use pdf2_render::ImageInterpolation;

#[test]
fn soft_masks_and_colour_keys_use_bicubic() {
    // A masked image no longer falls back to bilinear: the colour is filtered
    // by Catmull-Rom while the colour key and soft mask stay per-sample.
    for alpha in [&[255, 255, 255, 255][..], &[0, 85, 170, 255][..]] {
        let make = || Spec {
            image_extra: " /SMask 6 0 R",
            smask: Some(alpha),
            ..Spec::default()
        };
        let bilinear = render(make(), ImageInterpolation::Bilinear);
        let bicubic = render(make(), ImageInterpolation::Bicubic);
        assert_ne!(
            bilinear.canvas.pixels(),
            bicubic.canvas.pixels(),
            "SMask {alpha:?}"
        );
        assert_eq!(bicubic.report.to_string(), "all operators supported");
    }
    let make = || Spec {
        image_extra: " /Mask [0 0]",
        ..Spec::default()
    };
    let bilinear = render(make(), ImageInterpolation::Bilinear);
    let bicubic = render(make(), ImageInterpolation::Bicubic);
    assert_ne!(bilinear.canvas.pixels(), bicubic.canvas.pixels());
    assert_eq!(bicubic.report.to_string(), "all operators supported");
}

#[test]
fn colour_key_holes_show_the_backdrop_under_bicubic() {
    // A red page behind a 4x1 image whose first sample is colour-key masked:
    // the masked sample is skipped so the red shows through, while the last
    // sample paints white. The hole is the leftmost tenth of the image.
    let make = || Spec {
        pixels: &[0, 64, 128, 255],
        image_extra: " /Mask [0 0]",
        draw: "1 0 0 rg 0 0 40 40 re f q 40 0 0 40 0 0 cm /Im1 Do Q",
        ..Spec::default()
    };
    let bicubic = render(make(), ImageInterpolation::Bicubic);
    assert_eq!(bicubic.canvas.pixel(0, 20), Some([255, 0, 0, 255]));
    assert_eq!(bicubic.canvas.pixel(39, 20), Some([255, 255, 255, 255]));
    // The unmasked interior paints, so the image is not simply the backdrop.
    assert_ne!(bicubic.canvas.pixel(20, 20), Some([255, 0, 0, 255]));
}

#[test]
fn soft_mask_alpha_blends_under_bicubic() {
    // A red page behind a 4x1 image with an /SMask: the fully transparent
    // first sample shows red and the opaque last sample paints white.
    let make = || Spec {
        pixels: &[0, 64, 128, 255],
        image_extra: " /SMask 6 0 R",
        smask: Some(&[0, 85, 170, 255]),
        draw: "1 0 0 rg 0 0 40 40 re f q 40 0 0 40 0 0 cm /Im1 Do Q",
        ..Spec::default()
    };
    let bicubic = render(make(), ImageInterpolation::Bicubic);
    assert_eq!(bicubic.canvas.pixel(0, 20), Some([255, 0, 0, 255]));
    assert_eq!(bicubic.canvas.pixel(39, 20), Some([255, 255, 255, 255]));
}

#[test]
fn masked_rotated_sheared_and_clipped_render_uses_the_generic_kernel() {
    let make = || Spec {
        image_extra: " /Mask [0 0]",
        draw: "q 2 2 30 30 re W n 8 3 -2 7 5 5 cm /Im1 Do Q",
        ..Spec::default()
    };
    let bilinear = render(make(), ImageInterpolation::Bilinear);
    let bicubic = render(make(), ImageInterpolation::Bicubic);
    assert_ne!(bilinear.canvas.pixels(), bicubic.canvas.pixels());
    assert_eq!(bicubic.report.to_string(), "all operators supported");
}

/// A large colour-key-masked image: 1025x768 is cached, and drawn 400x300 it
/// is magnified once the page is rendered at 3x (1200x900).
fn large_masked_pdf() -> Vec<u8> {
    let width = 1025_usize;
    let height = 768_usize;
    let pixels = (0..width * height)
        .map(|index| {
            let x = index % width;
            let y = index / width;
            ((x * 3 + y * 5 + (x * y) % 251) % 256) as u8
        })
        .collect::<Vec<_>>();
    pdf(Spec {
        width: width as u32,
        height: height as u32,
        interpolate: true,
        pixels: &pixels,
        page: (400.0, 300.0),
        draw: "q 400 0 0 300 0 0 cm /Im1 Do Q",
        image_extra: " /Mask [0 0]",
        ..Spec::default()
    })
}

#[test]
fn native_magnification_uses_bicubic_on_a_masked_cache_hit() {
    let bytes = large_masked_pdf();
    let document = Document::open(bytes.as_slice()).expect("open large masked image");
    let warmed = cache();
    render_cached(&document, &warmed, 2.0, ImageInterpolation::Bilinear);
    let bicubic = render_cached(&document, &warmed, 3.0, ImageInterpolation::Bicubic);
    let bilinear = render_cached(&document, &warmed, 3.0, ImageInterpolation::Bilinear);
    assert_ne!(bicubic.canvas.pixels(), bilinear.canvas.pixels());
    assert_eq!(warmed.borrow().misses(), 1);
    assert_eq!(warmed.borrow().hits(), 2);

    let fresh = cache();
    let fresh_bicubic = render_cached(&document, &fresh, 3.0, ImageInterpolation::Bicubic);
    assert_eq!(bicubic.canvas.pixels(), fresh_bicubic.canvas.pixels());
}
