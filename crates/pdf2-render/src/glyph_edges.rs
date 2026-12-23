//! Cached device-space edge geometry for repeated glyph painting.
//!
//! A page of prose paints the same handful of glyph outlines thousands of
//! times, at the same scale and orientation, differing only by the pen
//! translation. Transforming every contour point and rebuilding each edge per
//! occurrence is most of a text page's raster cost. The cache stores each
//! glyph's edges in the linear part of its device transform; each paint adds
//! the translation, in the same order and precision as `Matrix::apply`, so the
//! rasterised bytes stay bit-for-bit identical.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
use crate::font::Glyph;
use crate::geom::{Matrix, Point};
use crate::raster::{Edge, FillScratch, fill_edges_scratch};

/// Edges starting from one transformed glyph point, before translation.
#[derive(Clone, Copy)]
struct BaseEdge {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

struct Entry {
    glyph: Rc<Glyph>,
    linear: [u64; 4],
    edges: Vec<BaseEdge>,
}

/// Bounded per-thread cache of glyph edges keyed by outline and linear transform.
struct GlyphEdgeCache {
    entries: Vec<Entry>,
}

/// Rough ceiling on cached edges (about 2 MiB of base geometry); clearing when
/// full keeps a document with hundreds of distinct glyphs bounded.
const MAX_EDGES: usize = 65_536;

impl GlyphEdgeCache {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn edges(&mut self, glyph: &Rc<Glyph>, transform: Matrix) -> &[BaseEdge] {
        let linear = [
            transform.a.to_bits(),
            transform.b.to_bits(),
            transform.c.to_bits(),
            transform.d.to_bits(),
        ];
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| Rc::ptr_eq(&entry.glyph, glyph) && entry.linear == linear)
        {
            return &self.entries[index].edges;
        }
        let edges = base_edges(&glyph.contours, transform);
        if self.entries.len() >= 1024
            || self
                .entries
                .iter()
                .map(|entry| entry.edges.len())
                .sum::<usize>()
                .saturating_add(edges.len())
                > MAX_EDGES
        {
            self.entries.clear();
        }
        self.entries.push(Entry {
            glyph: Rc::clone(glyph),
            linear,
            edges,
        });
        &self.entries.last().expect("just inserted").edges
    }
}

thread_local! {
    static CACHE: RefCell<GlyphEdgeCache> = RefCell::new(GlyphEdgeCache::new());
    static PAINTS: Cell<u32> = const { Cell::new(0) };
}

/// Short pages paint too few glyphs to amortise caching; only start using
/// the edge cache once a page has painted this many shared glyphs.
const CACHE_AFTER_PAINTS: u32 = 32;

/// Whether this page has painted enough shared glyphs to use the edge cache.
pub(crate) fn eligible(glyph: &Rc<Glyph>) -> bool {
    if Rc::strong_count(glyph) <= 1 {
        return false;
    }
    PAINTS.with(|paints| {
        let count = paints.get().saturating_add(1);
        paints.set(count);
        count > CACHE_AFTER_PAINTS
    })
}

/// Discard entries from a previous page render: glyph outlines are shared
/// per `Glyph`, so a new render starts fresh instead of scanning stale keys.
pub(crate) fn reset() {
    CACHE.with(|cache| cache.borrow_mut().entries.clear());
    PAINTS.with(|paints| paints.set(0));
}

/// The device edges of `contours` under the linear part of `transform`.
fn base_edges(contours: &[Vec<Point>], transform: Matrix) -> Vec<BaseEdge> {
    let mut edges = Vec::new();
    for polygon in contours {
        let Some(&first) = polygon.first() else {
            continue;
        };
        let mut start = first;
        for &end in polygon.iter().skip(1).chain(core::iter::once(&first)) {
            edges.push(BaseEdge {
                x0: transform.a * start.x + transform.c * start.y,
                y0: transform.b * start.x + transform.d * start.y,
                x1: transform.a * end.x + transform.c * end.y,
                y1: transform.b * end.x + transform.d * end.y,
            });
            start = end;
        }
    }
    edges
}

/// Paint one glyph outline through the cached edge geometry.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_glyph(
    canvas: &mut Canvas,
    mask: &ClipMask,
    glyph: &Rc<Glyph>,
    transform: Matrix,
    color: Color,
    alpha: f64,
    mode: BlendMode,
    scratch: &mut FillScratch,
) {
    let e = transform.e;
    let f = transform.f;
    scratch.edges.clear();
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        for edge in cache.edges(glyph, transform) {
            let x0 = edge.x0 + e;
            let y0 = edge.y0 + f;
            let x1 = edge.x1 + e;
            let y1 = edge.y1 + f;
            if (y0 - y1).abs() < f64::EPSILON {
                continue;
            }
            scratch.edges.push(Edge {
                x0,
                y0,
                low: y0.min(y1),
                high: y0.max(y1),
                dx_dy: (x1 - x0) / (y1 - y0),
                winding: if y1 > y0 { 1 } else { -1 },
            });
        }
    });
    fill_edges_scratch(canvas, mask, color, false, alpha, mode, scratch);
}
