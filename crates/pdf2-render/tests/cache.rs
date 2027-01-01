//! The decoded-image cache: the first render decodes the image with the tier
//! look-ahead on top, later renders reuse that grid, and a zoom decodes only
//! when it outruns the ladder.
//!
//! `tests/fixtures/big-image.pdf` is one 1600 × 1200 `/FlateDecode` image drawn
//! over a 400 × 300 pt page, so its long edge is over `IMAGE_CACHE_MIN_DIM` and
//! it takes the cached path. Every other fixture is small enough to stay on the
//! streaming path, which is why the golden images are unaffected.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use pdf2::Document;
use pdf2_render::{
    IMAGE_CACHE_BUDGET_BYTES, ImageCache, OptionalContentOverride, RenderOptions, RenderedPage,
    SharedImageCache, render_page_number, render_page_number_cached,
    render_page_number_with_override_cached,
};

/// The fixture's image is 1600 × 1200, so a render at `scale` decodes to
/// `400 * scale` × `300 * scale` until it reaches the image's own resolution.
const NATIVE_BYTES: usize = 1600 * 1200 * 3;

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn document() -> Document {
    let bytes = std::fs::read(repo("tests/fixtures/big-image.pdf")).expect("fixture");
    Document::open(bytes).expect("open")
}

fn options(scale: f64) -> RenderOptions {
    RenderOptions {
        scale,
        ..RenderOptions::default()
    }
}

fn cache() -> SharedImageCache {
    Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)))
}

fn render_at(document: &Document, cache: &SharedImageCache, scale: f64) -> RenderedPage {
    render_page_number_cached(document, 0, &options(scale), cache).expect("render")
}

/// The bytes a grid of `width` × `height` samples holds.
fn grid(width: u32, height: u32) -> usize {
    usize::try_from(width).unwrap() * usize::try_from(height).unwrap() * 3
}

#[test]
fn a_second_render_reuses_the_decoded_image() {
    let document = document();
    let cache = cache();
    let first = render_at(&document, &cache, 2.0);
    let second = render_at(&document, &cache, 2.0);
    assert_eq!(cache.borrow().misses(), 1, "the image is decoded once");
    assert_eq!(cache.borrow().hits(), 1, "the second render finds it");
    assert_eq!(
        first.canvas.pixels(),
        second.canvas.pixels(),
        "a cache hit paints exactly what a decode did"
    );
    // 400 × 300 pt at scale 2 is an 800 × 600 device box, decoded with
    // `CACHE_TIER_AHEAD` on top: one decode serves the first zoom steps.
    assert_eq!(cache.borrow().bytes(), grid(1200, 900));
}

#[test]
fn a_cached_override_render_reuses_the_decoded_image() {
    let document = document();
    let cache = cache();
    let overrides = OptionalContentOverride::new();
    let first =
        render_page_number_with_override_cached(&document, 0, &options(2.0), &overrides, &cache)
            .expect("render");
    let second =
        render_page_number_with_override_cached(&document, 0, &options(2.0), &overrides, &cache)
            .expect("render");
    assert_eq!(cache.borrow().misses(), 1, "the image is decoded once");
    assert_eq!(cache.borrow().hits(), 1, "the second render finds it");
    assert_eq!(first.canvas.pixels(), second.canvas.pixels());
}

#[test]
fn a_disabled_cache_decodes_every_time() {
    let document = document();
    let cache: SharedImageCache = Rc::new(RefCell::new(ImageCache::new(0)));
    let first = render_at(&document, &cache, 2.0);
    let second = render_at(&document, &cache, 2.0);
    assert_eq!(cache.borrow().misses(), 2, "every lookup decodes");
    assert_eq!(cache.borrow().hits(), 0);
    assert_eq!(cache.borrow().bytes(), 0, "nothing is stored");
    assert_eq!(
        first.canvas.pixels(),
        second.canvas.pixels(),
        "a disabled cache is still deterministic"
    );
}

#[test]
fn the_first_paint_draws_the_same_picture_as_an_uncached_render() {
    // A miss decodes the box it is drawn at with the look-ahead on top, so the
    // samples are read at 2/3 of the grid rather than one to one: the same
    // picture within a couple of levels, not the same bytes. That is the price
    // of a zoom that never waits for a decode, and it is paid once per image.
    let document = document();
    let cache = cache();
    let cached = render_at(&document, &cache, 2.0);
    let plain = render_page_number(&document, 0, &options(2.0)).expect("render");
    assert_eq!(
        (cached.canvas.width(), cached.canvas.height()),
        (plain.canvas.width(), plain.canvas.height())
    );
    // 800 × 600 read from a 1200 × 900 grid: the look-ahead, and not the cap.
    assert_eq!(cache.borrow().bytes(), grid(1200, 900));
    let (mut total, mut worst, mut count) = (0_u32, 0_u32, 0_u32);
    for (cached, plain) in cached
        .canvas
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(plain.canvas.pixels().as_chunks::<4>().0)
    {
        for channel in 0..3 {
            let difference = u32::from(cached[channel].abs_diff(plain[channel]));
            total += difference;
            worst = worst.max(difference);
            count += 1;
        }
    }
    let mean = f64::from(total) / f64::from(count.max(1));
    assert!(
        mean < 4.0,
        "the cached paint matches the uncached one: {mean}"
    );
    assert!(
        worst < 64,
        "no sample drifts further than a column: {worst}"
    );
}

#[test]
fn a_zoom_ladder_decodes_once_and_the_end_of_it_again() {
    let document = document();
    let cache = cache();
    // The first paint decodes the box with the look-ahead on top, so the first
    // zoom steps land inside it instead of one decode per step.
    render_at(&document, &cache, 1.0);
    assert_eq!(
        (cache.borrow().misses(), cache.borrow().bytes()),
        (1, grid(600, 450)),
        "the box with the look-ahead"
    );

    // 1.333 ×, 2 × and 2.25 × of the box all fit in 1.5 × the held grid:
    // one decode serves the ladder rather than a decode per zoom step.
    for scale in [4.0 / 3.0, 2.0, 2.25] {
        render_at(&document, &cache, scale);
        assert_eq!(
            cache.borrow().misses(),
            1,
            "no decode for {scale}× within the look-ahead"
        );
    }

    // 2.5× is past it: a decode with the look-ahead on top, which then serves
    // 3× and 4× (the held grid is 1500 × 1125, and 1600 × 1200 is 1.067 ×).
    render_at(&document, &cache, 2.5);
    assert_eq!(cache.borrow().misses(), 2);
    assert_eq!(
        cache.borrow().bytes(),
        grid(1500, 1125),
        "the look-ahead grid"
    );
    for scale in [3.0, 4.0] {
        render_at(&document, &cache, scale);
        assert_eq!(cache.borrow().misses(), 2, "{scale}× inside the look-ahead");
    }

    // 6× is past that: the whole 1600 × 1200 image is the end of the ladder,
    // and every further zoom samples it.
    render_at(&document, &cache, 6.0);
    assert_eq!(cache.borrow().misses(), 3);
    assert_eq!(cache.borrow().bytes(), NATIVE_BYTES);
    render_at(&document, &cache, 8.0);
    assert_eq!(cache.borrow().misses(), 3, "native is never re-decoded");

    // Zooming back out always samples what is held.
    render_at(&document, &cache, 1.0);
    assert_eq!(cache.borrow().misses(), 3, "zooming out never decodes");
    assert_eq!(cache.borrow().hits(), 7);
}

#[test]
fn the_page_still_draws_at_every_tier() {
    // A grid that lost its aspect ratio, or a tier computed past the canvas,
    // would show as an empty band: the corners and the centre of every scale are
    // painted, none of them the white background.
    let document = document();
    let cache = cache();
    for scale in [1.0, 2.0, 2.5, 4.0, 8.0] {
        let rendered = render_at(&document, &cache, scale);
        let (width, height) = (rendered.canvas.width(), rendered.canvas.height());
        // `paint_page` rounds the media box times the scale to the canvas.
        let expected = (
            (400.0 * scale).round() as u32,
            (300.0 * scale).round() as u32,
        );
        assert_eq!((width, height), expected, "a 400 × 300 pt page at {scale}×");
        for (x, y) in [
            (1, 1),
            (width - 2, 1),
            (1, height - 2),
            (width - 2, height - 2),
        ] {
            let pixel = rendered.canvas.pixel(x, y).expect("inside the canvas");
            assert!(
                pixel != [255, 255, 255, 255],
                "({x}, {y}) is painted, not background: {pixel:?}"
            );
        }
    }
}

#[test]
fn a_second_render_reuses_the_decoded_mesh() {
    // `mesh-shading.pdf` page 1 paints a type-4 mesh through `/S sh`; its
    // triangles are decoded from the shading stream on the first render and
    // held by the cache for every render after it.
    let bytes = std::fs::read(repo("tests/fixtures/mesh-shading.pdf")).expect("fixture");
    let document = Document::open(bytes).expect("open");
    let cache = cache();
    let first =
        render_page_number_cached(&document, 0, &RenderOptions::default(), &cache).expect("render");
    let second =
        render_page_number_cached(&document, 0, &RenderOptions::default(), &cache).expect("render");
    assert_eq!(cache.borrow().mesh_misses(), 1, "the mesh is decoded once");
    assert_eq!(cache.borrow().mesh_hits(), 1, "the second render finds it");
    assert_eq!(
        first.canvas.pixels(),
        second.canvas.pixels(),
        "a cache hit paints exactly what a decode did"
    );
    assert_eq!(
        first.report, second.report,
        "the report is the same either way"
    );
}

#[test]
fn a_disabled_cache_decodes_the_mesh_every_time() {
    let bytes = std::fs::read(repo("tests/fixtures/mesh-shading.pdf")).expect("fixture");
    let document = Document::open(bytes).expect("open");
    let cache: SharedImageCache = Rc::new(RefCell::new(ImageCache::new(0)));
    let first =
        render_page_number_cached(&document, 0, &RenderOptions::default(), &cache).expect("render");
    let second =
        render_page_number_cached(&document, 0, &RenderOptions::default(), &cache).expect("render");
    assert_eq!(cache.borrow().mesh_misses(), 2, "every lookup decodes");
    assert_eq!(cache.borrow().mesh_hits(), 0);
    assert_eq!(
        first.canvas.pixels(),
        second.canvas.pixels(),
        "a disabled cache is still deterministic"
    );
}
/// The inline-image fixture: the same 1600 × 1200 gradient as `big-image.pdf`,
/// but drawn as an inline image, so it has no object number to key a cache by.
fn inline_document() -> Document {
    let bytes = std::fs::read(repo("tests/fixtures/big-inline-image.pdf")).expect("fixture");
    Document::open(bytes).expect("open")
}

fn render_inline_at(document: &Document, cache: &SharedImageCache, scale: f64) -> RenderedPage {
    render_page_number_cached(document, 0, &options(scale), cache).expect("render")
}

#[test]
fn a_second_inline_render_reuses_the_decoded_image() {
    let document = inline_document();
    let cache = cache();
    let first = render_inline_at(&document, &cache, 2.0);
    let second = render_inline_at(&document, &cache, 2.0);
    assert_eq!(
        cache.borrow().misses(),
        1,
        "the inline image is decoded once"
    );
    assert_eq!(cache.borrow().hits(), 1, "the second render finds it");
    assert_eq!(
        first.canvas.pixels(),
        second.canvas.pixels(),
        "a cache hit paints exactly what a decode did"
    );
    // 400 × 300 pt at scale 2 is an 800 × 600 device box: the inline tier
    // holds the exact box the render reads, not a look-ahead grid.
    assert_eq!(cache.borrow().bytes(), grid(800, 600));
}

#[test]
fn a_disabled_cache_decodes_every_inline_image() {
    let document = inline_document();
    let cache: SharedImageCache = Rc::new(RefCell::new(ImageCache::new(0)));
    let first = render_inline_at(&document, &cache, 2.0);
    let second = render_inline_at(&document, &cache, 2.0);
    assert_eq!(cache.borrow().misses(), 2, "every lookup decodes");
    assert_eq!(cache.borrow().hits(), 0);
    assert_eq!(cache.borrow().bytes(), 0, "nothing is stored");
    assert_eq!(
        first.canvas.pixels(),
        second.canvas.pixels(),
        "a disabled cache is still deterministic"
    );
}

#[test]
fn the_first_inline_paint_draws_the_same_picture_as_an_uncached_render() {
    // The inline tier holds the exact box the render reads and paints it with
    // the stream's own sampling policy, so a cached render is byte-identical
    // to an uncached one — not merely within a tolerance.
    let document = inline_document();
    let cache = cache();
    let cached = render_inline_at(&document, &cache, 2.0);
    let plain = render_page_number(&document, 0, &options(2.0)).expect("render");
    assert_eq!(
        (cached.canvas.width(), cached.canvas.height()),
        (plain.canvas.width(), plain.canvas.height())
    );
    assert_eq!(
        cached.canvas.pixels(),
        plain.canvas.pixels(),
        "a cached inline render is byte-identical to an uncached one"
    );
}
