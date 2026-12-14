//! The decoded-image cache: a second render of the same page reuses the first
//! decode, and the cache changes no pixel of what it paints.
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

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn document() -> Document {
    let bytes = std::fs::read(repo("tests/fixtures/big-image.pdf")).expect("fixture");
    Document::open(bytes).expect("open")
}

/// 2 device pixels per point: the image is drawn at 800 × 600, over the cache's
/// 1 024-pixel floor, so the cached grid is not the device box.
fn options() -> RenderOptions {
    RenderOptions {
        scale: 2.0,
        ..RenderOptions::default()
    }
}

fn render(document: &Document, cache: &SharedImageCache) -> RenderedPage {
    render_page_number_cached(document, 0, &options(), cache).expect("render")
}

#[test]
fn a_second_render_reuses_the_decoded_image() {
    let document = document();
    let cache: SharedImageCache = Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)));
    let first = render(&document, &cache);
    let second = render(&document, &cache);
    assert_eq!(cache.borrow().misses(), 1, "the image is decoded once");
    assert_eq!(cache.borrow().hits(), 1, "the second render finds it");
    assert_eq!(
        first.canvas.pixels(),
        second.canvas.pixels(),
        "a cache hit paints exactly what a decode did"
    );
    // The grid is capped, so the cache holds at most the cap in each direction:
    // 1 600 is under `IMAGE_CACHE_MAX_DIM`, and the fixture's native size fits.
    let bytes = cache.borrow().bytes();
    assert!(bytes > 0, "the image is held");
    assert!(
        bytes <= IMAGE_CACHE_BUDGET_BYTES,
        "and inside the budget: {bytes}"
    );
}

#[test]
fn a_disabled_cache_decodes_every_time() {
    let document = document();
    let cache: SharedImageCache = Rc::new(RefCell::new(ImageCache::new(0)));
    let first = render(&document, &cache);
    let second = render(&document, &cache);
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
fn the_cached_grid_is_capped_and_still_draws_the_page() {
    // The page is a column pattern drawn over the whole media box, so a grid
    // that lost its aspect ratio would show as an empty band: the four corners
    // and the centre are all painted, none of them the white background.
    let document = document();
    let cache: SharedImageCache = Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)));
    let rendered = render(&document, &cache);
    let (width, height) = (rendered.canvas.width(), rendered.canvas.height());
    assert_eq!((width, height), (800, 600), "400 × 300 pt at scale 2");
    // The native grid fits under `IMAGE_CACHE_MAX_DIM`, so the cache holds the
    // whole image rather than a capped copy of it: three bytes per sample.
    assert_eq!(
        cache.borrow().bytes(),
        1600 * 1200 * 3,
        "the cached grid is the image's own resolution"
    );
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

#[test]
fn the_cached_path_paints_what_the_uncached_path_paints() {
    // The two paths decode at different resolutions — the streaming one to the
    // device box, the cache to the 1 600-pixel native grid — so the samples are
    // not expected to be identical, but the page must be the same picture. The
    // pattern's columns are 1 600 wide with a range of 255 across the page, so a
    // blended downsample lands within a few levels of the box-filtered one.
    let document = document();
    let cache: SharedImageCache = Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)));
    let cached = render(&document, &cache);
    let plain = render_page_number(&document, 0, &options()).expect("render");
    assert_eq!(
        (cached.canvas.width(), cached.canvas.height()),
        (plain.canvas.width(), plain.canvas.height())
    );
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
        "the cached page matches the uncached one: mean {mean}"
    );
    assert!(
        worst < 64,
        "no sample drifts further than a column: {worst}"
    );
}
