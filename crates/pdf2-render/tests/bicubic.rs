//! Opt-in Catmull-Rom image magnification through the public renderer.

use std::cell::RefCell;
use std::rc::Rc;

use pdf2::Document;
use pdf2_render::{
    IMAGE_CACHE_BUDGET_BYTES, ImageCache, ImageInterpolation, RenderOptions, RenderedPage,
    SharedImageCache, render_page_number, render_page_number_cached,
    render_page_number_cached_with_interpolation, render_page_number_with_interpolation,
};

#[derive(Clone, Copy)]
struct Spec<'a> {
    width: u32,
    height: u32,
    bits: u32,
    interpolate: bool,
    pixels: &'a [u8],
    page: (f64, f64),
    draw: &'a str,
    image_extra: &'a str,
    smask: Option<&'a [u8]>,
}

impl<'a> Default for Spec<'a> {
    fn default() -> Self {
        Self {
            width: 4,
            height: 1,
            bits: 8,
            interpolate: true,
            pixels: &[0, 0, 255, 255],
            page: (40.0, 40.0),
            draw: "q 40 0 0 40 0 0 cm /Im1 Do Q",
            image_extra: "",
            smask: None,
        }
    }
}

fn stream(dictionary: String, bytes: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dictionary} /Length {} >>\nstream\n", bytes.len()).into_bytes();
    out.extend_from_slice(bytes);
    out.extend_from_slice(b"\nendstream");
    out
}

fn assemble(objects: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn pdf(spec: Spec<'_>) -> Vec<u8> {
    let content = stream(String::new(), spec.draw.as_bytes());
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> >> >>",
        spec.page.0, spec.page.1
    );
    let image = stream(
        format!(
            "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent {} /Interpolate {}{}",
            spec.width,
            spec.height,
            spec.bits,
            if spec.interpolate { "true" } else { "false" },
            spec.image_extra
        ),
        spec.pixels,
    );
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        page.into_bytes(),
        content,
        image,
    ];
    if let Some(alpha) = spec.smask {
        objects.push(stream(
            format!(
                "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8",
                spec.width, spec.height
            ),
            alpha,
        ));
    }
    assemble(objects)
}

fn options(scale: f64) -> RenderOptions {
    RenderOptions {
        scale,
        ..RenderOptions::default()
    }
}

fn render_bytes(bytes: &[u8], scale: f64, interpolation: ImageInterpolation) -> RenderedPage {
    let document = Document::open(bytes).expect("open fixture");
    render_page_number_with_interpolation(&document, 0, &options(scale), interpolation)
        .expect("render fixture")
}

fn render(spec: Spec<'_>, interpolation: ImageInterpolation) -> RenderedPage {
    render_bytes(&pdf(spec), 1.0, interpolation)
}

fn cache() -> SharedImageCache {
    Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)))
}

fn render_cached(
    document: &Document,
    cache: &SharedImageCache,
    scale: f64,
    interpolation: ImageInterpolation,
) -> RenderedPage {
    render_page_number_cached_with_interpolation(document, 0, &options(scale), cache, interpolation)
        .expect("render")
}

#[test]
fn default_is_byte_identical_and_bicubic_is_opt_in() {
    let bytes = pdf(Spec::default());
    let document = Document::open(bytes.as_slice()).expect("open");
    let default = render_page_number(&document, 0, &RenderOptions::default()).expect("default");
    let bilinear = render_bytes(&bytes, 1.0, ImageInterpolation::Bilinear);
    let bicubic = render_bytes(&bytes, 1.0, ImageInterpolation::Bicubic);
    assert_eq!(default.canvas.pixels(), bilinear.canvas.pixels());
    assert_eq!(default.canvas.pixel(17, 5), Some([64, 64, 64, 255]));
    assert_eq!(bicubic.canvas.pixel(17, 5), Some([52, 52, 52, 255]));
    assert_ne!(default.canvas.pixels(), bicubic.canvas.pixels());
}

#[test]
fn uncached_interpolate_false_stays_nearest() {
    let spec = Spec {
        interpolate: false,
        ..Spec::default()
    };
    let bilinear = render(spec, ImageInterpolation::Bilinear);
    let bicubic = render(
        Spec {
            interpolate: false,
            ..Spec::default()
        },
        ImageInterpolation::Bicubic,
    );
    assert_eq!(bilinear.canvas.pixels(), bicubic.canvas.pixels());
    assert_eq!(bicubic.canvas.pixel(17, 5), Some([0, 0, 0, 255]));
}

#[test]
fn minification_keeps_the_existing_filter() {
    let pixels = (0..16).map(|value| value * 17).collect::<Vec<u8>>();
    let make = || Spec {
        width: 4,
        height: 4,
        pixels: &pixels,
        ..Spec::default()
    };
    let bytes = pdf(make());
    let bilinear = render_bytes(&bytes, 0.05, ImageInterpolation::Bilinear);
    let bicubic = render_bytes(&bytes, 0.05, ImageInterpolation::Bicubic);
    assert_eq!(bilinear.canvas.pixels(), bicubic.canvas.pixels());
}

fn packed(samples: &[u16], bits: u32) -> Vec<u8> {
    if bits == 16 {
        return samples
            .iter()
            .flat_map(|sample| sample.to_be_bytes())
            .collect();
    }
    let mut out = Vec::new();
    let mut current = 0_u32;
    let mut used = 0_u32;
    for &sample in samples {
        current = (current << bits) | u32::from(sample);
        used += bits;
        if used == 8 {
            out.push(current as u8);
            current = 0;
            used = 0;
        }
    }
    if used != 0 {
        out.push((current << (8 - used)) as u8);
    }
    out
}

#[test]
fn packed_and_sixteen_bit_inputs_use_the_same_eight_bit_pipeline() {
    for (bits, samples, expected) in [
        (1, vec![0, 1, 0, 1], vec![0, 255, 0, 255]),
        (2, vec![0, 1, 2, 3], vec![0, 85, 170, 255]),
        (4, vec![0, 5, 10, 15], vec![0, 85, 170, 255]),
        (8, vec![0, 85, 170, 255], vec![0, 85, 170, 255]),
        (16, vec![0, 21_845, 43_690, 65_535], vec![0, 85, 170, 255]),
    ] {
        let packed = packed(&samples, bits);
        let low = Spec {
            bits,
            pixels: &packed,
            ..Spec::default()
        };
        let reference = Spec {
            pixels: &expected,
            ..Spec::default()
        };
        for interpolation in [ImageInterpolation::Bilinear, ImageInterpolation::Bicubic] {
            let actual = render(low, interpolation);
            let expected = render(reference, interpolation);
            assert_eq!(
                actual.canvas.pixels(),
                expected.canvas.pixels(),
                "{bits}-bit input, {interpolation:?}"
            );
            assert_eq!(actual.report.to_string(), "all operators supported");
        }
    }
}

#[test]
fn soft_masks_and_colour_keys_fall_back_to_bilinear() {
    for alpha in [&[255, 255, 255, 255][..], &[0, 85, 170, 255][..]] {
        let make = || Spec {
            image_extra: " /SMask 6 0 R",
            smask: Some(alpha),
            ..Spec::default()
        };
        let bilinear = render(make(), ImageInterpolation::Bilinear);
        let bicubic = render(make(), ImageInterpolation::Bicubic);
        assert_eq!(bilinear.canvas.pixels(), bicubic.canvas.pixels());
    }
    let make = || Spec {
        image_extra: " /Mask [0 0]",
        ..Spec::default()
    };
    let bilinear = render(make(), ImageInterpolation::Bilinear);
    let bicubic = render(make(), ImageInterpolation::Bicubic);
    assert_eq!(bilinear.canvas.pixels(), bicubic.canvas.pixels());
}

#[test]
fn rotated_sheared_and_clipped_render_uses_the_generic_kernel() {
    let make = || Spec {
        draw: "q 2 2 30 30 re W n 8 3 -2 7 5 5 cm /Im1 Do Q",
        ..Spec::default()
    };
    let bilinear = render(make(), ImageInterpolation::Bilinear);
    let bicubic = render(make(), ImageInterpolation::Bicubic);
    assert_ne!(bilinear.canvas.pixels(), bicubic.canvas.pixels());
    assert_eq!(bicubic.canvas.pixel(0, 0), Some([255, 255, 255, 255]));
    assert_eq!(bicubic.report.to_string(), "all operators supported");
}

#[test]
fn a_fully_off_canvas_image_paints_nothing() {
    let make = || Spec {
        draw: "q 40 0 0 40 50 0 cm /Im1 Do Q",
        ..Spec::default()
    };
    let rendered = render(make(), ImageInterpolation::Bicubic);
    assert!(
        rendered
            .canvas
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [255, 255, 255, 255])
    );
}

fn large_pdf(interpolate: bool) -> Vec<u8> {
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
        interpolate,
        pixels: &pixels,
        page: (400.0, 300.0),
        draw: "q 400 0 0 300 0 0 cm /Im1 Do Q",
        ..Spec::default()
    })
}

#[test]
fn native_minification_is_stable_across_cache_histories() {
    let document = Document::open(large_pdf(true)).expect("open large image");
    let warmed_bilinear = cache();
    let warmed_bicubic = cache();
    for cache in [&warmed_bilinear, &warmed_bicubic] {
        render_cached(&document, cache, 1.0, ImageInterpolation::Bilinear);
    }
    let after_bilinear = render_cached(
        &document,
        &warmed_bilinear,
        2.0,
        ImageInterpolation::Bilinear,
    );
    let after_bicubic = render_cached(&document, &warmed_bicubic, 2.0, ImageInterpolation::Bicubic);

    let fresh_bilinear = cache();
    let fresh_bicubic = cache();
    let fresh_bilinear_page = render_cached(
        &document,
        &fresh_bilinear,
        2.0,
        ImageInterpolation::Bilinear,
    );
    let fresh_bicubic_page =
        render_cached(&document, &fresh_bicubic, 2.0, ImageInterpolation::Bicubic);

    // The held grids differ by history, so compare filter choice within each
    // identical history rather than comparing their resampled pixels directly.
    assert_eq!(
        after_bilinear.canvas.pixels(),
        after_bicubic.canvas.pixels()
    );
    assert_eq!(
        fresh_bilinear_page.canvas.pixels(),
        fresh_bicubic_page.canvas.pixels()
    );
    for cache in [&warmed_bilinear, &warmed_bicubic] {
        assert_eq!(cache.borrow().misses(), 1);
        assert_eq!(cache.borrow().hits(), 1);
    }
    for cache in [&fresh_bilinear, &fresh_bicubic] {
        assert_eq!(cache.borrow().misses(), 1);
        assert_eq!(cache.borrow().hits(), 0);
    }
}

#[test]
fn native_magnification_uses_bicubic_on_a_cache_hit() {
    let document = Document::open(large_pdf(true)).expect("open large image");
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

#[test]
fn minified_cached_output_is_unchanged() {
    let document = Document::open(large_pdf(true)).expect("open large image");
    let default_cache = cache();
    let bilinear_cache = cache();
    let bicubic_cache = cache();
    for scale in [2.0, 1.0] {
        let default = render_page_number_cached(&document, 0, &options(scale), &default_cache)
            .expect("default render");
        let bilinear = render_cached(
            &document,
            &bilinear_cache,
            scale,
            ImageInterpolation::Bilinear,
        );
        let bicubic = render_cached(
            &document,
            &bicubic_cache,
            scale,
            ImageInterpolation::Bicubic,
        );
        assert_eq!(
            default.canvas.pixels(),
            bilinear.canvas.pixels(),
            "scale {scale}"
        );
        assert_eq!(
            bilinear.canvas.pixels(),
            bicubic.canvas.pixels(),
            "scale {scale}"
        );
    }
    assert_eq!(bicubic_cache.borrow().misses(), 1);
    assert_eq!(bicubic_cache.borrow().hits(), 1);
}

#[test]
fn cached_interpolate_false_preserves_the_existing_override() {
    let document = Document::open(large_pdf(false)).expect("open large image");
    let bilinear_cache = cache();
    let bicubic_cache = cache();
    for scale in [1.0, 2.0] {
        let bilinear = render_cached(
            &document,
            &bilinear_cache,
            scale,
            ImageInterpolation::Bilinear,
        );
        let bicubic = render_cached(
            &document,
            &bicubic_cache,
            scale,
            ImageInterpolation::Bicubic,
        );
        assert_eq!(
            bilinear.canvas.pixels(),
            bicubic.canvas.pixels(),
            "scale {scale}"
        );
    }
    assert_eq!(bicubic_cache.borrow().misses(), 1);
    assert_eq!(bicubic_cache.borrow().hits(), 1);
}

/// A large low-bit image: 1032 pixels wide clears `IMAGE_CACHE_MIN_DIM`, is
/// a multiple of 8 so `packed` byte-aligns rows, and drawn 1100x50 magnifies both axes.
fn large_low_bit_spec(pixels: &[u8], bits: u32) -> Spec<'_> {
    Spec {
        width: 1032,
        height: 8,
        bits,
        pixels,
        page: (1100.0, 50.0),
        draw: "q 1100 0 0 50 0 0 cm /Im1 Do Q",
        ..Spec::default()
    }
}

/// A low-bit `/Interpolate true` image widens to the same 8-bit grid as the
/// equivalent 8-bit image, so both bicubic entry points must agree byte for
/// byte; the cached tier holds the decode, and bicubic must actually engage.
#[test]
fn low_bit_interpolate_true_uses_bicubic_through_both_entry_points() {
    for (bits, mask) in [(1_u32, 1_u16), (2, 3), (4, 15)] {
        let samples: Vec<u16> = (0..1032 * 8)
            .map(|index| ((index * 5 + index / 1032 * 3) % (u32::from(mask) + 1)) as u16)
            .collect();
        let packed = packed(&samples, bits);
        let expected: Vec<u8> = samples
            .iter()
            .map(|&sample| (u32::from(sample) * 255 / u32::from(mask)) as u8)
            .collect();
        let bytes = pdf(large_low_bit_spec(&packed, bits));
        let document = Document::open(bytes.as_slice()).expect("open");
        let uncached = render_bytes(&bytes, 1.0, ImageInterpolation::Bicubic);
        let cache = cache();
        let first = render_cached(&document, &cache, 1.0, ImageInterpolation::Bicubic);
        let second = render_cached(&document, &cache, 1.0, ImageInterpolation::Bicubic);
        let reference = render_bytes(
            &pdf(large_low_bit_spec(&expected, 8)),
            1.0,
            ImageInterpolation::Bicubic,
        );
        let bilinear = render_bytes(&bytes, 1.0, ImageInterpolation::Bilinear);
        assert_eq!(cache.borrow().misses(), 1, "{bits}-bit misses");
        assert_eq!(cache.borrow().hits(), 1, "{bits}-bit hits");
        for (name, page) in [("cached", &first), ("hit", &second), ("8-bit", &reference)] {
            assert_eq!(
                page.canvas.pixels(),
                uncached.canvas.pixels(),
                "{bits}-bit {name}"
            );
        }
        assert_ne!(
            uncached.canvas.pixels(),
            bilinear.canvas.pixels(),
            "{bits}-bit fallback"
        );
    }
}
