//! The decoded-image cache: a second render of the same page reuses the first
//! decode, the cache changes no pixel of a first paint, and a zoom decodes a
//! finer grid only once it is asked for.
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
    IMAGE_CACHE_BUDGET_BYTES, ImageCache, RenderOptions, RenderedPage, SharedImageCache,
    render_page_number, render_page_number_cached,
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
    // 400 × 300 pt at scale 2 is a 800 × 600 device box, which is what the first
    // render decodes: not the image's 1600 × 1200 native grid.
    assert_eq!(cache.borrow().bytes(), grid(800, 600));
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
fn the_first_paint_costs_what_an_uncached_render_costs() {
    // A miss decodes the device box, which is the grid the streaming path
    // decodes, so the cached first paint is the uncached paint and not an
    // approximation of it. Anything else here would show as a slower first
    // render of every image-heavy page — the trade the cache is supposed not to
    // make.
    let document = document();
    let cache = cache();
    let cached = render_at(&document, &cache, 2.0);
    let plain = render_page_number(&document, 0, &options(2.0)).expect("render");
    assert_eq!(cached.canvas.pixels(), plain.canvas.pixels());
}

#[test]
fn a_zoom_decodes_ahead_so_the_next_step_is_free() {
    let document = document();
    let cache = cache();
    // 400 × 300 pt at scale 1 is a 400 × 300 device box: the first paint.
    render_at(&document, &cache, 1.0);
    assert_eq!(
        (cache.borrow().misses(), cache.borrow().bytes()),
        (1, grid(400, 300))
    );

    // 1.333 × the held grid is inside the hysteresis: 533 × 400 from 400 × 300.
    render_at(&document, &cache, 4.0 / 3.0);
    assert_eq!(
        cache.borrow().misses(),
        1,
        "no decode within the hysteresis"
    );

    // Twice it: a decode, and `CACHE_TIER_AHEAD` past the 800 × 600 box asked
    // for, so the 1 200 × 900 grid serves the next step too.
    render_at(&document, &cache, 2.0);
    assert_eq!(cache.borrow().misses(), 2);
    assert_eq!(
        cache.borrow().bytes(),
        grid(1200, 900),
        "the look-ahead grid"
    );

    // The step that would have been a second decode, at exactly the size held.
    render_at(&document, &cache, 3.0);
    assert_eq!(cache.borrow().misses(), 2, "the look-ahead covered 3×");

    // 4× needs 1600 × 1200, which is 1.333 × of the held 1200 × 900: served.
    render_at(&document, &cache, 4.0);
    assert_eq!(cache.borrow().misses(), 2);

    // 8× is past the hysteresis and past the native size: the whole image,
    // which is the end of the ladder.
    render_at(&document, &cache, 8.0);
    assert_eq!(cache.borrow().misses(), 3);
    assert_eq!(cache.borrow().bytes(), NATIVE_BYTES);

    // Zooming back out always samples what is held.
    render_at(&document, &cache, 1.0);
    assert_eq!(cache.borrow().misses(), 3, "zooming out never decodes");
    assert_eq!(cache.borrow().hits(), 4);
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
