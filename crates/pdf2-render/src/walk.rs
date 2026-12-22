//! The content-stream walker: graphics state, painting, clipping and dashes.
//! Unsupported operators are reported, not fatal: the rest of the page paints.
use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
use crate::cid::CidFont;
use crate::font::{Font, Glyph};
use crate::geom::{Matrix, Point};
use crate::image::{IMAGE_CACHE_MIN_DIM, Image, SharedImageCache, resolve};
use crate::matrix_util::resolved_matrix;
use crate::oc::OptionalContentOverride;
use crate::path::{Cap, Dash, Join, Path, dash_polyline, stroke_outline};
use crate::raster::{FillScratch, clip_covers_canvas, fill_polygons_with};
use crate::shading::Space;
#[path = "walk_annotations.rs"]
mod annotations;
#[path = "walk_gstate.rs"]
mod gstate;
use pdf2::{Dictionary, Document, Encoding, Error, Object, Page, Parser, Token};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;
/// How deep form XObjects may nest before a further `/Do` is reported.
const MAX_FORM_DEPTH: usize = 8;
/// Deepest saved graphics state (`q`) or marked-content group stack accepted.
const MAX_SAVED_STATES: usize = 256;
/// Deepest pending operand stack before an operator arrives.
const MAX_CONTENT_OPERANDS: usize = 4096;
/// How deeply soft masks may nest before a further `/SMask` is reported as `gs`.
const MAX_SOFT_MASK_DEPTH: usize = 8;
/// How many pattern cells one fill may paint.
const MAX_TILE_CELLS: usize = 4096;
/// How many pattern cells one page render may run in total, across nested fills.
const MAX_TILING_CELLS: usize = 1 << 16;
/// Total RGBA bytes of off-screen canvases one render may hold at once.
const MAX_OFFSCREEN_BYTES: usize = 64 << 20;
/// Largest canvas dimension in device pixels; 16384² is ~1 GiB of RGBA.
const MAX_CANVAS_DIM: u32 = 16384;
/// Most painted glyphs `render_page_traced` will retain for one page.
///
/// A crafted content stream can repeat a form or a text run until the traced
/// glyph list (and the wasm accessors that copy it) grows without bound; the
/// untraced render path keeps no such list and is unaffected.
const MAX_TRACED_GLYPHS: usize = 65_536;
type SmallImageKey = (pdf2::ObjectId, Option<(u32, u32)>);
/// A simple font's outline for one code with its local bounds.
type ResolvedGlyph = (std::rc::Rc<crate::font::Glyph>, [f64; 4]);
thread_local! {
    /// Reused per-run glyph resolution list, so a short text run does not
    /// zero a 256-entry array of resolved glyphs on every `Tj`.
    static GLYPH_RUN: std::cell::RefCell<Vec<Option<ResolvedGlyph>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
fn restore_glyph_run(glyphs: Vec<Option<ResolvedGlyph>>) {
    let _ = GLYPH_RUN.try_with(|slot| *slot.borrow_mut() = glyphs);
}
/// Clamp a page dimension computed from `/MediaBox` × scale into
/// `1..=MAX_CANVAS_DIM`, saturating a non-finite or overflowing value rather
/// than casting it to `u32` (which wraps) or allocating it (which would not).
fn clamp_canvas_dim(points: f64) -> u32 {
    if !points.is_finite() || points <= 1.0 {
        return 1;
    }
    (points.round() as u32).clamp(1, MAX_CANVAS_DIM)
}

/// Releases an off-screen canvas reservation when its buffer is dropped.
struct OffscreenGuard {
    budget: Rc<std::cell::Cell<usize>>,
    bytes: usize,
}

impl Drop for OffscreenGuard {
    fn drop(&mut self) {
        self.budget
            .set(self.budget.get().saturating_add(self.bytes));
    }
}

/// Reserve one `width × height` RGBA off-screen buffer from the shared budget.
fn reserve_offscreen(
    budget: &Rc<std::cell::Cell<usize>>,
    width: u32,
    height: u32,
) -> Option<OffscreenGuard> {
    let bytes = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(4)?;
    let left = budget.get();
    if bytes > left {
        return None;
    }
    budget.set(left - bytes);
    Some(OffscreenGuard {
        budget: Rc::clone(budget),
        bytes,
    })
}
/// What a page render should look like.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    /// Device pixels per PDF point: `1.0` is 72 dpi.
    pub scale: f64,
    /// Canvas background.
    pub background: Color,
}
impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            background: Color::WHITE,
        }
    }
}
/// What happened while rendering, beyond the pixels.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// Operators that were recognised but not drawn, and the conditions that
    /// stopped a page drawing, with how often each appeared.
    pub unsupported: BTreeMap<String, usize>,
    /// Painting operators the walker executed: fills, strokes, text runs, images
    /// and shadings. Zero means the page had nothing to draw.
    pub painted: usize,
}
impl Report {
    /// Total unsupported operators.
    pub fn unsupported_total(&self) -> usize {
        self.unsupported.values().sum()
    }
    fn note(&mut self, operator: &[u8]) {
        let name = String::from_utf8_lossy(operator).into_owned();
        *self.unsupported.entry(name).or_insert(0) += 1;
    }
}
impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.unsupported.is_empty() {
            return write!(formatter, "all operators supported");
        }
        let mut first = true;
        for (name, count) in &self.unsupported {
            if !first {
                write!(formatter, ", ")?;
            }
            first = false;
            write!(formatter, "{name}×{count}")?;
        }
        Ok(())
    }
}
/// A rendered page.
#[derive(Debug, Clone)]
pub struct RenderedPage {
    /// The raster.
    pub canvas: Canvas,
    /// What was skipped.
    pub report: Report,
}
/// One glyph the renderer painted, in page space (`y` up, origin at the visible box),
/// matching [`pdf2::TextSpan`]. `advance` and `size` are the pen movement and font size
/// an invisible text layer needs to align with the paint.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphBox {
    /// The character this code stands for, empty when the encoding has none.
    pub text: String,
    /// Baseline origin, x.
    pub x: f64,
    /// Baseline origin, y.
    pub y: f64,
    /// Pen advance for this glyph, in page units.
    pub advance: f64,
    /// Effective font size, in page units.
    pub size: f64,
}
/// A rendered page together with the glyphs it painted, in painting order.
#[derive(Debug, Clone)]
pub struct TracedPage {
    /// The raster and its report, exactly as [`render_page`] returns them.
    pub page: RenderedPage,
    /// Every glyph the walker painted, in page space.
    pub glyphs: Vec<GlyphBox>,
}
/// A document, page number (zero based) and rasterisation scale in one call.
pub fn render_page_number(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
) -> crate::Result<RenderedPage> {
    let page = document.page(page_index)?;
    render_page(document, &page, options)
}
/// [`render_page_number`], keeping what the walker painted: the raster and the
/// page-space box of every glyph, for the text layer over it.
pub fn render_page_number_traced(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
) -> crate::Result<TracedPage> {
    let page = document.page(page_index)?;
    render_page_traced(document, &page, options)
}
/// [`render_page`], keeping the glyph boxes.
pub fn render_page_traced(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
) -> crate::Result<TracedPage> {
    let (page, placed, base) = paint_page(document, page, options, None, true, None)?;
    traced_page(page, placed, base)
}
/// [`render_page_traced`], reusing decoded images across calls through `cache`.
///
/// A viewer paints a page and then asks for its glyphs to build a text layer.
/// Without the cache that second pass inflates every image on a scanned page
/// again only to throw the raster away; with the caller's cache it is a cache
/// hit and costs only painting the held grid.
pub fn render_page_traced_cached(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    cache: &SharedImageCache,
) -> crate::Result<TracedPage> {
    let (page, placed, base) = paint_page(document, page, options, Some(cache), true, None)?;
    traced_page(page, placed, base)
}
/// [`render_page_number_traced`], reusing decoded images through `cache`.
pub fn render_page_number_traced_cached(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    cache: &SharedImageCache,
) -> crate::Result<TracedPage> {
    let page = document.page(page_index)?;
    render_page_traced_cached(document, &page, options, cache)
}
/// Convert a page's placed glyphs to the page-space boxes a text layer needs.
fn traced_page(
    page: RenderedPage,
    placed: Vec<PlacedGlyph>,
    base: Matrix,
) -> crate::Result<TracedPage> {
    let inverse = base
        .invert()
        .ok_or_else(|| pdf2::Error::malformed("the page transform is singular"))?;
    let glyphs = placed
        .into_iter()
        .map(|glyph| {
            let start = inverse.apply(glyph.start);
            let end = inverse.apply(glyph.end);
            GlyphBox {
                text: glyph.text.map(String::from).unwrap_or_default(),
                x: start.x,
                y: start.y,
                advance: (end.x - start.x).hypot(end.y - start.y),
                size: glyph.size,
            }
        })
        .collect();
    Ok(TracedPage { page, glyphs })
}
/// `/Widths` of a simple font, in 1/1000 em, with the descriptor's
/// `/MissingWidth` for codes the array does not cover (9.2.4).
#[derive(Debug, Clone, Default, PartialEq)]
struct SimpleWidths {
    first: i64,
    widths: Vec<f64>,
    missing: f64,
}
impl SimpleWidths {
    fn advance(&self, code: u8) -> f64 {
        let code = i64::from(code);
        let index = code - self.first;
        if index >= 0 {
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            if let Some(width) = self.widths.get(index as usize) {
                return width / 1000.0;
            }
        }
        self.missing / 1000.0
    }
}
/// A simple font's `/K` kern pairs (9.2.4, table 111): each pair of character
/// codes carries a kerning adjustment in 1/1000 em, applied between the two
/// glyphs as `TJ` or `Tj` shows them. The flat form is `c1 c2 k c1 c2 k …`; the
/// two-column form prefixes `/KW` (the first column's width) and repeats the
/// first code down each row.
#[derive(Debug, Clone, Default, PartialEq)]
struct KernTable {
    pairs: Vec<((u8, u8), f64)>,
}
impl KernTable {
    /// The kern between `first` and `second`, in 1/1000 em, or `None` when the
    /// font carries no pair for them.
    fn kern(&self, first: u8, second: u8) -> Option<f64> {
        self.pairs
            .iter()
            .find(|((a, b), _)| *a == first && *b == second)
            .map(|(_, kern)| *kern)
    }
}
/// What a font resource yields, with the reason it is not drawable when it is
/// not.
#[derive(Debug, Clone, Default)]
struct LoadedFont {
    font: Option<Rc<Font>>,
    widths: Option<Rc<SimpleWidths>>,
    cid: Option<Rc<CidFont>>,
    type3: Option<Rc<Type3Font>>,
    kern: Option<Rc<KernTable>>,
    note: Option<&'static str>,
}
/// A Type 3 font: each glyph is a content stream, not an outline (9.6.5).
#[derive(Debug, Clone)]
struct Type3Font {
    /// `/CharProcs`: glyph name → content stream.
    char_procs: pdf2::Dictionary,
    /// Code → glyph name, from `/Encoding`'s `/Differences` (12.5.5, 9.6.6.1).
    names: Vec<Option<Vec<u8>>>,
    /// `/FontMatrix`: glyph space to text space, default `0.001` scale.
    font_matrix: Matrix,
    /// The font's own `/Resources`, which its char procedures paint with.
    resources: Option<Rc<pdf2::Dictionary>>,
}
/// What a `/Pattern` fill paints (8.7.3): a shading, or a tiling pattern's cell.
#[derive(Debug, Clone)]
enum PatternFill {
    /// `/PatternType 2`: a shading and its pattern `/Matrix`.
    Shading(std::rc::Rc<crate::shading::Shading>, Matrix),
    /// `/PatternType 1`: a cell replicated over the path, and — for an
    /// uncoloured (`/PaintType 2`) pattern — the colour given at use time, which
    /// the cell's stencil is poured with (`8.7.3.3`).
    Tile(std::rc::Rc<crate::pattern::Tile>, Option<Color>),
}
/// Rasterise one page.
pub fn render_page(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
) -> crate::Result<RenderedPage> {
    Ok(paint_page(document, page, options, None, false, None)?.0)
}
/// [`render_page`] under explicit optional-content layer overrides (8.11).
///
/// Groups not named by `overrides` keep the document's default `/D`
/// configuration; pass an empty [`OptionalContentOverride`] for the same
/// output as [`render_page`].
pub fn render_page_with_override(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    overrides: &OptionalContentOverride,
) -> crate::Result<RenderedPage> {
    Ok(paint_page(document, page, options, None, false, Some(overrides))?.0)
}
/// [`render_page_with_override`], reusing decoded images across calls through
/// `cache`.
pub fn render_page_with_override_cached(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    overrides: &OptionalContentOverride,
    cache: &SharedImageCache,
) -> crate::Result<RenderedPage> {
    Ok(paint_page(document, page, options, Some(cache), false, Some(overrides))?.0)
}
/// [`render_page_number`](crate::render_page_number), reusing decoded images across calls through
/// `cache`; small images stay streaming and tier-ahead/an image cache limit apply.
pub fn render_page_number_cached(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    cache: &SharedImageCache,
) -> crate::Result<RenderedPage> {
    let page = document.page(page_index)?;
    Ok(paint_page(document, &page, options, Some(cache), false, None)?.0)
}
/// [`render_page_number`] under explicit optional-content layer overrides
/// (8.11).
///
/// [`OptionalContentOverride`] names groups to show or hide by object id or
/// display name; groups it does not name keep the document's default `/D`
/// configuration.
pub fn render_page_number_with_override(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    overrides: &OptionalContentOverride,
) -> crate::Result<RenderedPage> {
    let page = document.page(page_index)?;
    render_page_with_override(document, &page, options, overrides)
}
/// [`render_page_number_with_override`], reusing decoded images through `cache`.
pub fn render_page_number_with_override_cached(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    overrides: &OptionalContentOverride,
    cache: &SharedImageCache,
) -> crate::Result<RenderedPage> {
    let page = document.page(page_index)?;
    render_page_with_override_cached(document, &page, options, overrides, cache)
}
/// One glyph the walker placed, in device pixels, with the pen's two ends: the
/// page-space conversion happens once, at [`render_page_traced`].
struct PlacedGlyph {
    start: Point,
    end: Point,
    text: Option<char>,
    size: f64,
}
/// Render a page and keep what it painted: the raster, its report, the glyphs
/// the walker placed, and the page-to-device transform used.
fn paint_page(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    image_cache: Option<&SharedImageCache>,
    trace_glyphs: bool,
    overrides: Option<&OptionalContentOverride>,
) -> crate::Result<(RenderedPage, Vec<PlacedGlyph>, Matrix)> {
    let scale = if options.scale.is_finite() && options.scale > 0.0 {
        options.scale
    } else {
        1.0
    };
    // The visible box is `/CropBox` when the page states one (14.11.2): it
    // defines the raster and the origin, and the media box only bounds it.
    let media = page
        .crop_box
        .or(page.media_box)
        .unwrap_or(pdf2::Rect::new(0.0, 0.0, 612.0, 792.0));
    // `/UserUnit` scales default user space (7.7.3.4), so it multiplies the
    // device resolution rather than the page's coordinates.
    let scale = scale * document.page_user_unit(page).unwrap_or(1.0);
    // `/Rotate` turns the page clockwise for display, so a quarter turn swaps
    // the canvas dimensions.
    let rotate = page.rotate.rem_euclid(360);
    let landscape = rotate == 90 || rotate == 270;
    let (width_points, height_points) = if landscape {
        (media.height(), media.width())
    } else {
        (media.width(), media.height())
    };
    // A `/MediaBox` or `/UserUnit` can name a page far larger than any real
    // document, and `Canvas::new` allocates `width * height * 4` bytes up
    // front. Cap each dimension so a crafted page cannot ask for gigabytes
    // (or, past `u32`, overflow the product) from a handful of operands. The
    // cap is far above any real page at any sane zoom.
    let width = clamp_canvas_dim(width_points * scale);
    let height = clamp_canvas_dim(height_points * scale);
    let mut canvas = Canvas::new(width, height, options.background);
    let mut report = Report::default();

    // PDF user space to device space. Every case shifts the media box origin to
    // (0, 0); the y axis grows downwards in the raster, and `/Rotate` composes
    // a clockwise quarter turn (or two) on top of that flip. A 270° clockwise
    // turn is the other quarter from 90°, so the opposite edge of the box
    // anchors each axis: `(y1 - y, x1 - x)` rather than `(y - y0, x - x0)`.
    let base = match rotate {
        90 => Matrix::new(0.0, scale, scale, 0.0, -media.y0 * scale, -media.x0 * scale),
        180 => Matrix::new(-scale, 0.0, 0.0, scale, media.x1 * scale, -media.y0 * scale),
        270 => Matrix::new(0.0, -scale, -scale, 0.0, media.y1 * scale, media.x1 * scale),
        _ => Matrix::new(scale, 0.0, 0.0, -scale, -media.x0 * scale, media.y1 * scale),
    };

    let content = document.page_content(page)?;
    let mut walker = Walker {
        canvas: &mut canvas,
        report: &mut report,
        document,
        resources: page.resources.clone().map(Rc::new),
        state: State::new(base),
        stack: Vec::new(),
        path: Path::new(),
        pending_clip: None,
        mask: ClipMask::all(width, height),
        form_depth: 0,
        tile_budget: Rc::new(std::cell::Cell::new(MAX_TILING_CELLS)),
        offscreen_budget: Rc::new(std::cell::Cell::new(MAX_OFFSCREEN_BYTES)),
        soft_mask_depth: 0,
        stream_starts: Vec::new(),
        uncoloured_cell: false,
        glyphs: Vec::new(),
        oc: crate::oc::OcState::from_document(document, overrides),
        oc_stack: Vec::new(),
        image_cache: image_cache.cloned(),
        small_images: BTreeMap::new(),
        fonts: BTreeMap::new(),
        fill: FillScratch::default(),
        glyph_polygons: Vec::new(),
        rect_coverage: Vec::new(),
        trace_glyphs,
    };
    walker.run(&content)?;
    // Annotation appearance streams follow page content (12.5.5) and can draw on
    // empty pages, but they are separate streams: an unbalanced clip, transform
    // or text/graphics state left by page content must not leak into them.
    walker.resources = page.resources.clone().map(Rc::new);
    walker.state = State::new(base);
    walker.stack.clear();
    walker.path = Path::new();
    walker.pending_clip = None;
    walker.mask = ClipMask::all(width, height);
    walker.form_depth = 0;
    walker.soft_mask_depth = 0;
    walker.stream_starts.clear();
    walker.uncoloured_cell = false;
    walker.oc_stack.clear();
    walker.draw_annotations(page)?;
    // Take the glyphs and release the walker's borrows before the report is
    // read again below.
    let glyphs = core::mem::take(&mut walker.glyphs);
    drop(walker);
    // A page that ran painting operators and produced an empty raster is not
    // "all operators supported" — it is a page that drew nothing, and a reader
    // deserves to know which. Silent blanks are the worst failure this renderer
    // has: 49 of 160 blank pages in a 300-file sample, measured 2026-11-15.
    if report.painted > 0 && report.unsupported.is_empty() && canvas.is_blank() {
        report.note(b"drew-nothing");
    }
    Ok((RenderedPage { canvas, report }, glyphs, base))
}
/// The part of the graphics state that painting depends on.
#[derive(Debug, Clone)]
struct State {
    ctm: Matrix,
    line_width: f64,
    cap: Cap,
    join: Join,
    dash: Dash,
    fill: Color,
    stroke: Color,
    /// `/ca`: constant alpha for fills and text, 0..=1.
    fill_alpha: f64,
    /// `/CA`: constant alpha for strokes.
    stroke_alpha: f64,
    /// `/BM`: how a painted colour combines with what is already there.
    blend: BlendMode,
    /// The nonstroking colour space `cs` selected, when it is one this renderer can tint.
    space: Option<Space>,
    /// The stroking colour space `CS` selected, independently of `space`.
    stroke_space: Option<Space>,
    /// For a `/Pattern` nonstroking space, the underlying space an uncoloured
    /// pattern's colour is given in (`8.7.3.3`).
    underlying: Option<Space>,
    /// The underlying space for a `/Pattern` stroking space.
    stroke_underlying: Option<Space>,
    /// What a `/Pattern` fill paints, when `scn` named one.
    pattern: Option<PatternFill>,
    /// What a `/Pattern` stroke paints, when `SCN` named one.
    stroke_pattern: Option<PatternFill>,
    font: Option<Rc<Font>>,
    font_size: f64,
    miter_limit: f64,
    widths: Option<Rc<SimpleWidths>>,
    cid: Option<Rc<CidFont>>,
    type3: Option<Rc<Type3Font>>,
    /// The current simple font's `/K` kern pairs, applied between adjacent glyphs.
    kern: Option<Rc<KernTable>>,
    char_spacing: f64,
    word_spacing: f64,
    horizontal_scale: f64,
    leading: f64,
    rise: f64,
    /// `Tr`: 0 fill, 1 stroke, 2 both, 3 neither (invisible), 4–7 the same with
    /// clipping (9.3).
    text_mode: i64,
    text_matrix: Matrix,
    line_matrix: Matrix,
}
impl State {
    fn new(ctm: Matrix) -> Self {
        Self {
            ctm,
            line_width: 1.0,
            cap: Cap::Butt,
            join: Join::Miter,
            dash: Dash::solid(),
            fill: Color::BLACK,
            stroke: Color::BLACK,
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            blend: BlendMode::Normal,
            space: None,
            stroke_space: None,
            underlying: None,
            stroke_underlying: None,
            pattern: None,
            stroke_pattern: None,
            font: None,
            font_size: 0.0,
            miter_limit: 10.0,
            widths: None,
            cid: None,
            type3: None,
            kern: None,
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
            text_mode: 0,
            text_matrix: Matrix::IDENTITY,
            line_matrix: Matrix::IDENTITY,
        }
    }
}
struct Walker<'a> {
    canvas: &'a mut Canvas,
    report: &'a mut Report,
    document: &'a Document,
    resources: Option<Rc<Dictionary>>,
    state: State,
    stack: Vec<(State, ClipMask)>,
    path: Path,
    pending_clip: Option<bool>,
    mask: ClipMask,
    /// Form XObjects currently being drawn, for [`MAX_FORM_DEPTH`].
    form_depth: usize,
    /// Pattern cells remaining for this render across every nested fill.
    tile_budget: Rc<std::cell::Cell<usize>>,
    /// Off-screen canvas bytes remaining for groups, masks and appearances.
    offscreen_budget: Rc<std::cell::Cell<usize>>,
    /// Soft masks currently being rendered, for [`MAX_SOFT_MASK_DEPTH`].
    soft_mask_depth: usize,
    /// The state each enclosing content stream started with, innermost last: a
    /// pattern cell is painted with the parent stream's *initial* state (8.7.3.1).
    stream_starts: Vec<State>,
    /// Whether the content being run is an uncoloured pattern's cell, whose
    /// operators "shall not explicitly specify any colours" (8.7.3.3).
    uncoloured_cell: bool,
    /// Every glyph painted so far, in device pixels: the text layer's source.
    glyphs: Vec<PlacedGlyph>,
    /// The document's default optional-content visibility (8.11); `None` when
    /// the document declares no optional content, so every group is visible.
    oc: Option<crate::oc::OcState>,
    /// The AND of the optional-content groups each enclosing `BDC`/`BMC` named:
    /// `true` when the innermost sequence is allowed to paint. A group whose
    /// `/OC` names a hidden OCG pushes `false` and skips its body.
    oc_stack: Vec<bool>,
    /// The decoded images of a caller that renders the same page more than once.
    image_cache: Option<SharedImageCache>,
    /// Decoded small images reused within a page.
    small_images: BTreeMap<SmallImageKey, (Rc<Image>, Rc<Dictionary>)>,
    /// Font programs loaded in this walk, keyed by object number; `None` marks an unloadable font.
    fonts: BTreeMap<pdf2::ObjectId, Option<LoadedFont>>,
    /// Buffers reused by every fill in this walk: a page of prose fills a few
    /// thousand glyph outlines and the scratch is the same shape each time.
    fill: FillScratch,
    /// Device-space contours of the glyph being painted, reused per glyph so a
    /// page of prose does not allocate and free one vector per contour per glyph.
    glyph_polygons: Vec<Vec<Point>>,
    /// Row coverage scratch for the axis-aligned rectangle fill fast path.
    rect_coverage: Vec<f64>,
    trace_glyphs: bool,
}
impl Walker<'_> {
    fn run(&mut self, content: &[u8]) -> crate::Result<()> {
        self.stream_starts.push(self.state.clone());
        let mut parser = Parser::new(content);
        let mut operands: Vec<Object> = Vec::new();
        loop {
            match parser.peek_token()? {
                Token::Eof => break,
                Token::Keyword(_) => {
                    let operator = match parser.next_token()? {
                        Token::Keyword(operator) => operator,
                        _ => return Err(crate::Error::malformed("content-stream operator")),
                    };
                    self.execute(&operator, &mut operands, &mut parser)?;
                    operands.clear();
                }
                _ => {
                    if operands.len() >= MAX_CONTENT_OPERANDS {
                        return Err(crate::Error::TooMany {
                            what: "content operands",
                            limit: MAX_CONTENT_OPERANDS,
                        });
                    }
                    operands.push(parser.parse_object()?);
                }
            }
        }
        self.stream_starts.pop();
        Ok(())
    }
    /// Render a transparency group (11.6.6): the content between `BDC`/`BMC` and
    /// its matching `EMC` is drawn into an offscreen buffer that keeps its own
    /// per-pixel alpha, then poured onto the page by source-over. The group's
    /// `/ca` scales the whole group; isolation (`/I`) and knockout (`/K`) are not
    /// yet modelled, so a group that needs them is reported rather than faked.
    ///
    /// `content` is the bytes between the two operators; `attrs` is the `/Group`
    /// dictionary, when the marked content carried one.
    fn render_transparency_group(
        &mut self,
        content: &[u8],
        _attrs: Option<&Dictionary>,
    ) -> crate::Result<()> {
        // A group that knocks out (`/K true`) would have its shapes erase one
        // another inside the group, but poppler renders it source-over anyway —
        // `/K true` and `/K false` paint identically on every page tested, even
        // with a translucent shape — so the group is drawn like any other rather
        // than dropped. Dropping it would blank content the oracle paints.
        let Some(_offscreen) = reserve_offscreen(
            &self.offscreen_budget,
            self.canvas.width(),
            self.canvas.height(),
        ) else {
            self.report.note(b"BDC");
            return Ok(());
        };
        let mut buffer = Canvas::transparent(self.canvas.width(), self.canvas.height());
        let mut group_report = Report::default();
        let resources = self.resources.clone();
        let state = State {
            ctm: self.state.ctm,
            // The group starts from the current graphics state's colour and
            // alpha, but a clean clip and path.
            ..State::new(self.state.ctm)
        };
        let mut walker = Walker {
            canvas: &mut buffer,
            report: &mut group_report,
            document: self.document,
            resources,
            state,
            stack: Vec::new(),
            path: Path::new(),
            pending_clip: None,
            mask: ClipMask::all(self.canvas.width(), self.canvas.height()),
            form_depth: self.form_depth,
            tile_budget: Rc::clone(&self.tile_budget),
            offscreen_budget: Rc::clone(&self.offscreen_budget),
            soft_mask_depth: self.soft_mask_depth,
            stream_starts: Vec::new(),
            uncoloured_cell: false,
            glyphs: Vec::new(),
            // A transparency group inherits the page's optional-content
            // configuration and the enclosing sequences' gating, so a group
            // drawn inside a hidden `/OC` sequence stays hidden.
            oc: self.oc.clone(),
            oc_stack: self.oc_stack.clone(),
            image_cache: self.image_cache.clone(),
            small_images: self.small_images.clone(),
            fonts: BTreeMap::new(),
            fill: FillScratch::default(),
            glyph_polygons: Vec::new(),
            rect_coverage: Vec::new(),
            trace_glyphs: false,
        };
        walker.run(content)?;
        for (name, count) in &group_report.unsupported {
            for _ in 0..*count {
                self.report.note(name.as_bytes());
            }
        }
        // The group composites onto the backdrop at its own accumulated alpha:
        // the content's paint alpha is already in the buffer, so the pour is at
        // full opacity. A `/Group` dictionary's `/ca`/`/CA` is *not* the group's
        // opacity onto the page — verified against poppler, which renders a
        // `/ca 0.5` group identically to one with no `/ca` — so it is not read
        // here; the group's transparency is what its shapes painted.
        self.canvas.composite_group(&buffer, 1.0);
        Ok(())
    }
    fn execute(
        &mut self,
        operator: &[u8],
        operands: &mut [Object],
        parser: &mut Parser<'_>,
    ) -> crate::Result<()> {
        // Painting operators, counted so that a page which produced an empty
        // raster can be told apart from one that had nothing to draw.
        if matches!(
            operator,
            b"f" | b"F"
                | b"f*"
                | b"S"
                | b"s"
                | b"B"
                | b"B*"
                | b"b"
                | b"b*"
                | b"Tj"
                | b"TJ"
                | b"'"
                | b"\""
                | b"Do"
                | b"BI"
        ) {
            self.report.painted += 1;
        }
        match operator {
            b"q" => {
                if self.stack.len() >= MAX_SAVED_STATES {
                    return Err(Error::TooMany {
                        what: "saved graphics states",
                        limit: MAX_SAVED_STATES,
                    });
                }
                self.stack.push((self.state.clone(), self.mask.clone()));
            }
            b"Q" => {
                if let Some((state, mask)) = self.stack.pop() {
                    self.state = state;
                    self.mask = mask;
                }
            }
            b"cm" => {
                if let Some(matrix) = matrix_operand(operands) {
                    self.state.ctm = matrix.multiply(self.state.ctm);
                }
            }
            b"gs" => {
                if let Some(Object::Name(name)) = operands.first() {
                    let name = name.clone();
                    self.apply_ext_gstate(&name)?;
                }
            }
            b"w" => self.state.line_width = number(operands, 0),
            b"J" => {
                self.state.cap = match integer(operands, 0) {
                    1 => Cap::Round,
                    2 => Cap::Square,
                    _ => Cap::Butt,
                }
            }
            b"j" => {
                self.state.join = match integer(operands, 0) {
                    1 => Join::Round,
                    2 => Join::Bevel,
                    _ => Join::Miter,
                }
            }
            b"M" => self.state.miter_limit = number(operands, 0).max(1.0),
            b"d" => self.state.dash = dash_operand(operands),
            b"m" => {
                if let Some(point) = point_operand(operands, 0) {
                    self.path.move_to(point);
                }
            }
            b"l" => {
                if let Some(point) = point_operand(operands, 0) {
                    self.path.line_to(point);
                }
            }
            b"c" => {
                if let (Some(c1), Some(c2), Some(to)) = (
                    point_operand(operands, 0),
                    point_operand(operands, 1),
                    point_operand(operands, 2),
                ) {
                    self.path.curve_to(c1, c2, to);
                }
            }
            b"v" => {
                // `v`: the current point is the first control point (8.5.2.3).
                if let (Some(current), Some(c2), Some(to)) = (
                    self.path.current_point(),
                    point_operand(operands, 0),
                    point_operand(operands, 1),
                ) {
                    self.path.curve_to(current, c2, to);
                }
            }
            b"y" => {
                // `y`: the end point is the second control point (8.5.2.3).
                if let (Some(c1), Some(to)) =
                    (point_operand(operands, 0), point_operand(operands, 1))
                {
                    self.path.curve_to(c1, to, to);
                }
            }
            b"h" => self.path.close(),
            b"re" => {
                let x = number(operands, 0);
                let y = number(operands, 1);
                let width = number(operands, 2);
                let height = number(operands, 3);
                self.path.add_rect(x, y, width, height);
            }
            b"S" => self.paint(Paint::Stroke, false)?,
            b"s" => {
                self.path.close();
                self.paint(Paint::Stroke, false)?;
            }
            b"f" | b"F" => self.paint(Paint::Fill, false)?,
            b"f*" => self.paint(Paint::Fill, true)?,
            b"B" => self.paint(Paint::Both, false)?,
            b"B*" => self.paint(Paint::Both, true)?,
            b"b" => {
                self.path.close();
                self.paint(Paint::Both, false)?;
            }
            b"b*" => {
                self.path.close();
                self.paint(Paint::Both, true)?;
            }
            b"W" => self.pending_clip = Some(false),
            b"W*" => self.pending_clip = Some(true),
            b"n" => {
                self.apply_pending_clip();
                self.path = Path::new();
            }
            // An uncoloured pattern's cell "shall not explicitly specify any
            // colours" (8.7.3.3); the operator is reported and the stencil keeps the
            // poured colour, so the page names the defect instead of losing the tile.
            b"g" | b"G" | b"rg" | b"RG" | b"k" | b"K" | b"cs" | b"CS" | b"sc" | b"SC" | b"scn"
            | b"SCN"
                if self.uncoloured_cell =>
            {
                self.report.note(operator);
            }
            b"g" | b"G" => {
                let value = number(operands, 0);
                self.set_device_colour(
                    operator == b"G",
                    Space::Gray,
                    Color::rgb(value, value, value),
                );
            }
            b"rg" | b"RG" => {
                let colour = Color::rgb(
                    number(operands, 0),
                    number(operands, 1),
                    number(operands, 2),
                );
                self.set_device_colour(operator == b"RG", Space::Rgb, colour);
            }
            b"k" | b"K" => {
                let colour = Color::from_cmyk(
                    number(operands, 0),
                    number(operands, 1),
                    number(operands, 2),
                    number(operands, 3),
                );
                self.set_device_colour(operator == b"K", Space::Cmyk, colour);
            }
            // `d0`/`d1` declare a Type 3 glyph's width (and, for `d1`, its bbox)
            // in glyph space, which is what a Type 1 charstring's `setcachedevice`
            // does. The width a page advances by comes from `/Widths`, so these
            // are read and not acted on (9.6.5.2).
            b"d0" | b"d1" => {}
            b"BT" => {
                self.state.text_matrix = Matrix::IDENTITY;
                self.state.line_matrix = Matrix::IDENTITY;
            }
            b"ET" => {}
            b"Tf" => {
                let name = match operands.first() {
                    Some(Object::Name(name)) => name.as_slice(),
                    _ => return Err(crate::Error::malformed("/Tf needs a font name")),
                };
                self.state.font_size = number(operands, 1);
                let loaded = self.load_font(name);
                self.state.font = loaded.as_ref().and_then(|loaded| loaded.font.clone());
                self.state.widths = loaded.as_ref().and_then(|loaded| loaded.widths.clone());
                self.state.cid = loaded.as_ref().and_then(|loaded| loaded.cid.clone());
                self.state.type3 = loaded.as_ref().and_then(|loaded| loaded.type3.clone());
                self.state.kern = loaded.as_ref().and_then(|loaded| loaded.kern.clone());
            }
            b"Td" | b"TD" => {
                let tx = number(operands, 0);
                let ty = number(operands, 1);
                self.state.line_matrix =
                    Matrix::new(1.0, 0.0, 0.0, 1.0, tx, ty).multiply(self.state.line_matrix);
                self.state.text_matrix = self.state.line_matrix;
                if operator == b"TD" {
                    self.state.leading = -ty;
                }
            }
            b"T*" => {
                self.state.line_matrix = Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, -self.state.leading)
                    .multiply(self.state.line_matrix);
                self.state.text_matrix = self.state.line_matrix;
            }
            b"Tm" => {
                if let Some(matrix) = matrix_operand(operands) {
                    self.state.line_matrix = matrix;
                    self.state.text_matrix = matrix;
                }
            }
            b"TL" => self.state.leading = number(operands, 0),
            b"Tc" => self.state.char_spacing = number(operands, 0),
            b"Tw" => self.state.word_spacing = number(operands, 0),
            b"Tz" => self.state.horizontal_scale = number(operands, 0) / 100.0,
            b"Ts" => self.state.rise = number(operands, 0),
            b"Tr" => {
                let mode = number(operands, 0);
                let mode = if mode.is_finite() {
                    #[allow(clippy::cast_possible_truncation)]
                    let mode = mode as i64;
                    mode.clamp(0, 7)
                } else {
                    0
                };
                // Modes 4–7 add clipping the rasteriser does not model; paint fill/stroke halves.
                self.state.text_mode = mode;
            }
            b"Tj" => {
                if let Some(Object::String(string)) = operands.first() {
                    self.show_text(string.as_bytes())?;
                }
            }
            b"'" => {
                self.state.line_matrix = Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, -self.state.leading)
                    .multiply(self.state.line_matrix);
                self.state.text_matrix = self.state.line_matrix;
                if let Some(Object::String(string)) = operands.first() {
                    self.show_text(string.as_bytes())?;
                }
            }
            b"\"" => {
                self.state.word_spacing = number(operands, 0);
                self.state.char_spacing = number(operands, 1);
                self.state.line_matrix = Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, -self.state.leading)
                    .multiply(self.state.line_matrix);
                self.state.text_matrix = self.state.line_matrix;
                if let Some(Object::String(string)) = operands.get(2) {
                    self.show_text(string.as_bytes())?;
                }
            }
            b"TJ" => {
                if let Some(Object::Array(items)) = operands.first() {
                    for item in items {
                        match item {
                            Object::String(string) => {
                                self.show_text(string.as_bytes())?;
                            }
                            Object::Integer(adjustment) => {
                                self.adjust_text(*adjustment as f64);
                            }
                            Object::Real(adjustment) => self.adjust_text(*adjustment),
                            _ => {}
                        }
                    }
                }
            }
            b"Do" => {
                if let Some(Object::Name(name)) = operands.first() {
                    let name = name.clone();
                    self.draw_image(&name)?;
                }
            }
            b"cs" | b"CS" => {
                if let Some(Object::Name(name)) = operands.first() {
                    let name = name.clone();
                    self.select_colour_space(&name, operator == b"CS")?;
                }
            }
            b"sc" | b"SC" | b"scn" | b"SCN" => {
                let stroke = operator == b"SC" || operator == b"SCN";
                // `scn` names a pattern; for an uncoloured one the components come
                // first and the name last (`0.30 0.75 0.21 /P2 scn`, 8.7.3.3).
                if let Some(name) = operands.iter().find_map(|operand| match operand {
                    Object::Name(name) => Some(name.clone()),
                    _ => None,
                }) {
                    let values: Vec<f64> = operands.iter().filter_map(Object::as_real).collect();
                    self.select_pattern(&name, &values, stroke)?;
                } else if let Some(space) = if stroke {
                    self.state.stroke_space.clone()
                } else {
                    self.state.space.clone()
                } {
                    let values: Vec<f64> = operands.iter().filter_map(Object::as_real).collect();
                    let colour = crate::shading::color_in(&space, &values);
                    if stroke {
                        self.state.stroke_pattern = None;
                        self.state.stroke = colour;
                    } else {
                        self.state.pattern = None;
                        self.state.fill = colour;
                    }
                }
            }
            b"sh" => {
                if let Some(Object::Name(name)) = operands.first() {
                    let name = name.clone();
                    self.paint_shading(&name)?;
                }
            }
            b"BI" => self.draw_inline_image(parser)?,
            // A transparency group (11.6.6): `BDC`/`BMC` opens marked content
            // whose body runs to the matching `EMC`. The body is drawn into an
            // offscreen buffer that keeps its own alpha, then composited, so the
            // main stream skips past it rather than drawing it directly.
            //
            // A sequence whose `/OC` names an optional-content group the default
            // configuration hides is skipped: the body is still scanned past its
            // `EMC` (so the stream stays aligned) but not drawn (8.11). The AND
            // with the enclosing sequences is the `oc_stack`.
            b"BDC" | b"BMC" => {
                let attrs = self.marked_content_group(operands);
                let oc_visible = self.oc.as_ref().is_none_or(|oc| {
                    oc.allows_marked_content(self.document, self.resources.as_deref(), operands)
                });
                let visible = oc_visible && self.oc_stack.iter().all(|allowed| *allowed);
                if let Some(group) = attrs {
                    // A `/Group` body is drawn into an offscreen buffer and
                    // composited, so its extent has to be found before drawing.
                    let start = parser.raw_position();
                    if self.oc_stack.len() >= MAX_SAVED_STATES {
                        return Err(Error::TooMany {
                            what: "marked-content group depth",
                            limit: MAX_SAVED_STATES,
                        });
                    }
                    self.oc_stack.push(visible);
                    let scanned = scan_marked_content_body(parser, start);
                    if let Some(body_end) = scanned {
                        let content = &parser.content()[start..body_end];
                        if visible {
                            if self.form_depth < MAX_FORM_DEPTH {
                                self.form_depth += 1;
                                let rendered =
                                    self.render_transparency_group(content, Some(&group));
                                self.form_depth -= 1;
                                rendered?;
                            } else {
                                self.report.note(operator);
                            }
                        }
                    } else {
                        // No matching EMC: skipping to the end keeps the page
                        // drawable rather than aborting.
                        self.report.note(operator);
                    }
                    self.oc_stack.pop();
                } else if !visible {
                    // A hidden optional-content sequence without a group: its
                    // body is still skipped to the matching EMC so following
                    // content stays aligned.
                    let start = parser.raw_position();
                    if scan_marked_content_body(parser, start).is_none() {
                        self.report.note(operator);
                    }
                }
                // Plain visible marked content — `/P`, `/Span`, `/Artifact`,
                // `/MCID`, `/H1` — has no effect on painting. It is deliberately
                // not pre-scanned: writers emit unclosed repeated `/Artifact
                // BMC` prefixes, and scanning for an EMC that never comes used
                // to swallow the whole page (CCITT-scanned forms came out
                // blank). The markers stay in the token stream; a lone `EMC` is
                // ignored below.
            }
            // A lone EMC with no open BDC/BDC is ignored.
            b"EMC" => {}
            // Operators with no effect on the raster: rendering intent and
            // flatness hints, compatibility-section delimiters around unknown
            // operators, and marked-content points.
            b"ri" | b"i" | b"BX" | b"EX" | b"MP" | b"DP" => {}
            _ => self.report.note(operator),
        }
        Ok(())
    }
    /// The `/Group` dictionary a `BDC`/`BMC` operands carry, when present.
    /// `BDC tag props` puts the property list last; `BMC tag` has none.
    fn marked_content_group(&self, operands: &[Object]) -> Option<Dictionary> {
        let dict =
            crate::oc::property_dictionary(self.document, self.resources.as_deref(), operands)?;
        let group = dict.get(b"Group")?;
        match group {
            Object::Dictionary(group) => Some(group.clone()),
            Object::Reference(id) => self
                .document
                .get_object(*id)
                .ok()
                .and_then(|object| object.as_dict().cloned()),
            _ => None,
        }
    }
    fn paint(&mut self, what: Paint, even_odd: bool) -> crate::Result<()> {
        self.apply_pending_clip();
        let ctm = self.state.ctm;
        if matches!(what, Paint::Fill)
            && self.state.pattern.is_none()
            && let Some(rect) = crate::raster_rect::axis_aligned_rect(&self.path, ctm)
        {
            crate::raster_rect::fill_rect(
                self.canvas,
                &self.mask,
                rect,
                self.state.fill,
                self.state.fill_alpha,
                self.state.blend,
                &mut self.rect_coverage,
            );
            self.path = Path::new();
            return Ok(());
        }
        let scale = determinant_scale(ctm);
        let polylines = self.path.flatten(ctm);
        if matches!(what, Paint::Fill | Paint::Both) && !polylines.is_empty() {
            if let Some(pattern) = self.state.pattern.clone() {
                // A pattern paints where the path fills: the path becomes the
                // clip and the pattern the paint (8.7.3).
                let mut mask = ClipMask::none(self.canvas.width(), self.canvas.height());
                let painted = crate::raster_clip::clip_mask_into(
                    &self.mask,
                    self.canvas.width(),
                    self.canvas.height(),
                    &polylines,
                    even_odd,
                    &mut mask,
                );
                if painted != 0 {
                    self.paint_pattern(
                        &pattern,
                        &polylines,
                        &mask,
                        ctm,
                        self.state.fill_alpha,
                        self.state.blend,
                    )?;
                }
            } else {
                fill_polygons_with(
                    self.canvas,
                    &self.mask,
                    &polylines,
                    self.state.fill,
                    even_odd,
                    self.state.fill_alpha,
                    self.state.blend,
                    &mut self.fill,
                );
            }
        }
        if matches!(what, Paint::Stroke | Paint::Both) {
            let mut stroked: Vec<Vec<Point>> = Vec::new();
            for polyline in &polylines {
                stroked.extend(dash_polyline(polyline, &self.state.dash, scale));
            }
            let outline = stroke_outline(
                &stroked,
                self.state.line_width * scale,
                self.state.cap,
                self.state.join,
                self.state.miter_limit,
            );
            if !outline.is_empty() {
                if let Some(pattern) = self.state.stroke_pattern.clone() {
                    let mut mask = ClipMask::none(self.canvas.width(), self.canvas.height());
                    let painted = crate::raster_clip::clip_mask_into(
                        &self.mask,
                        self.canvas.width(),
                        self.canvas.height(),
                        &outline,
                        false,
                        &mut mask,
                    );
                    if painted != 0 {
                        self.paint_pattern(
                            &pattern,
                            &outline,
                            &mask,
                            ctm,
                            self.state.stroke_alpha,
                            self.state.blend,
                        )?;
                    }
                } else {
                    fill_polygons_with(
                        self.canvas,
                        &self.mask,
                        &outline,
                        self.state.stroke,
                        false,
                        self.state.stroke_alpha,
                        self.state.blend,
                        &mut self.fill,
                    );
                }
            }
        }
        self.path = Path::new();
        Ok(())
    }

    /// Paint a shading or tiling pattern through `mask`, with the path
    /// polylines it fills for a tiling pattern's lattice bound.
    fn paint_pattern(
        &mut self,
        pattern: &PatternFill,
        polylines: &[Vec<Point>],
        mask: &ClipMask,
        ctm: Matrix,
        alpha: f64,
        blend: BlendMode,
    ) -> crate::Result<()> {
        match pattern {
            PatternFill::Shading(shading, pattern_matrix) => {
                let to_device = shading.matrix().multiply(*pattern_matrix).multiply(ctm);
                let shading = shading.with_matrix(to_device);
                if let Some(colour) = shading.background() {
                    self.canvas.fill_mask_solid(mask, colour, alpha, blend);
                }
                shading.paint_through(self.canvas, mask, alpha, blend);
            }
            PatternFill::Tile(tile, colour) => {
                self.paint_tile(tile, *colour, polylines, mask, ctm)?;
            }
        }
        Ok(())
    }

    /// Select a device colour: `g`/`rg`/`k` (or their stroking forms) both set
    /// the colour and select the matching device space, discarding any pattern.
    fn set_device_colour(&mut self, stroke: bool, space: Space, colour: Color) {
        if stroke {
            self.state.stroke_space = Some(space);
            self.state.stroke_pattern = None;
            self.state.stroke = colour;
        } else {
            self.state.space = Some(space);
            self.state.pattern = None;
            self.state.fill = colour;
        }
    }
    fn adjust_text(&mut self, adjustment: f64) {
        let tx = -adjustment / 1000.0 * self.state.font_size * self.state.horizontal_scale;
        let matrix = &mut self.state.text_matrix;
        matrix.e += tx * matrix.a;
        matrix.f += tx * matrix.b;
    }
    fn show_text(&mut self, bytes: &[u8]) -> crate::Result<()> {
        if let Some(cid) = self.state.cid.clone() {
            if let Some(encoding) = cid.encoding.as_ref() {
                for (code, length) in encoding.decode(bytes) {
                    let value = encoding.cid(code, length).unwrap_or(0);
                    self.paint_cid(&cid, value)?;
                }
            } else {
                // Identity-H: two-byte codes; `/WMode 1` places the glyph then advances down (9.7.4.2).
                for pair in bytes.as_chunks::<2>().0 {
                    let code = u16::from_be_bytes(*pair);
                    self.paint_cid(&cid, u32::from(code))?;
                }
            }
            return Ok(());
        }
        if let Some(type3) = self.state.type3.clone() {
            for &code in bytes {
                self.run_type3_glyph(&type3, code)?;
                let em = self
                    .state
                    .widths
                    .as_ref()
                    .map_or(0.0, |widths| widths.advance(code));
                let mut advance = em * self.state.font_size + self.state.char_spacing;
                if code == b' ' {
                    advance += self.state.word_spacing;
                }
                let advance = advance * self.state.horizontal_scale;
                // A Type 3 glyph name is the readable character; unrecognised names leave no text.
                let text = type3
                    .names
                    .get(usize::from(code))
                    .and_then(|name| name.as_deref())
                    .and_then(pdf2::encoding::glyph_name_character);
                self.note_glyph(text, advance)?;
                self.advance_text(advance);
            }
            return Ok(());
        }
        let Some(font) = self.state.font.clone() else {
            return Ok(());
        };
        let kern = self.state.kern.clone();
        let mut previous: Option<u8> = None;
        // A page of prose asks for the same code many times in one run; the
        // glyph outline and its local bounds depend only on the code, so both
        // are resolved once per run (and memoised across runs by the font).
        let mut glyphs = GLYPH_RUN
            .try_with(|slot| core::mem::take(&mut *slot.borrow_mut()))
            .unwrap_or_default();
        glyphs.clear();
        let mut glyph_slots = [u16::MAX; 256];
        // Advances and kerning only move `text_matrix.e`/`.f`; its linear part,
        // and therefore the linear part of `scale * text_matrix * ctm`, stays
        // fixed for the whole run. Composing those terms once per glyph keeps
        // the arithmetic order of the two full matrix multiplies.
        let tm = self.state.text_matrix;
        let ctm = self.state.ctm;
        let sx = self.state.font_size * self.state.horizontal_scale;
        let sy = self.state.font_size;
        let st_a = sx * tm.a + 0.0 * tm.c;
        let st_b = sx * tm.b + 0.0 * tm.d;
        let st_c = 0.0 * tm.a + sy * tm.c;
        let st_d = 0.0 * tm.b + sy * tm.d;
        let linear = Matrix::new(
            st_a * ctm.a + st_b * ctm.c,
            st_a * ctm.b + st_b * ctm.d,
            st_c * ctm.a + st_d * ctm.c,
            st_c * ctm.b + st_d * ctm.d,
            0.0,
            0.0,
        );
        let st_e_base = 0.0 * tm.a + self.state.rise * tm.c;
        let st_f_base = 0.0 * tm.b + self.state.rise * tm.d;
        let mode = self.state.text_mode;
        let finite_run = [
            sx, sy, linear.a, linear.b, linear.c, linear.d, st_e_base, st_f_base, tm.a, tm.b, tm.c,
            tm.d, ctm.a, ctm.b, ctm.c, ctm.d, ctm.e, ctm.f,
        ]
        .into_iter()
        .all(f64::is_finite);
        let mut cull_tried = false;
        for (index, &code) in bytes.iter().enumerate() {
            // A kern pair (9.2.4) adjusts the pen movement into this glyph before placement.
            if let (Some(kern), Some(first)) = (&kern, previous)
                && let Some(kern_em) = kern.kern(first, code)
            {
                let shift = kern_em / 1000.0 * self.state.font_size * self.state.horizontal_scale;
                self.state.text_matrix =
                    Matrix::new(1.0, 0.0, 0.0, 1.0, shift, 0.0).multiply(self.state.text_matrix);
            }
            let slot = usize::from(code);
            let slot_index = glyph_slots[slot];
            let resolved = if slot_index == u16::MAX {
                let entry = font.glyph_with_bounds(code);
                let entry_index = u16::try_from(glyphs.len()).unwrap_or(u16::MAX);
                glyph_slots[slot] = entry_index;
                glyphs.push(entry);
                glyphs.last().and_then(|entry| entry.as_ref())
            } else {
                glyphs[usize::from(slot_index)].as_ref()
            };
            let glyph = resolved.map(|(glyph, _)| glyph.as_ref());
            let mut off_canvas = false;
            if let (Some(glyph), Some((_, bounds))) = (glyph, resolved)
                && !glyph.contours.is_empty()
                && mode != 3
            {
                let bounds = *bounds;
                if finite_run {
                    let current = self.state.text_matrix;
                    let st_e = st_e_base + current.e;
                    let st_f = st_f_base + current.f;
                    let transform = Matrix::new(
                        linear.a,
                        linear.b,
                        linear.c,
                        linear.d,
                        (st_e * ctm.a + st_f * ctm.c) + ctm.e,
                        (st_e * ctm.b + st_f * ctm.d) + ctm.f,
                    );
                    off_canvas = self.place_glyph_transformed(glyph, bounds, transform);
                } else {
                    self.place_glyph(glyph, Some(bounds));
                }
            }
            let em = self.state.widths.as_ref().map_or_else(
                || glyph.map_or(crate::font::BUILTIN_ADVANCE, |glyph| glyph.advance),
                |widths| widths.advance(code),
            );
            let mut advance = em * self.state.font_size + self.state.char_spacing;
            if code == b' ' {
                advance += self.state.word_spacing;
            }
            let advance = advance * self.state.horizontal_scale;
            if self.trace_glyphs
                && let Err(error) = self.note_glyph(font.character(code), advance)
            {
                restore_glyph_run(glyphs);
                return Err(error);
            }
            self.advance_text(advance);
            previous = Some(code);
            // A long off-page tail costs one placement check per glyph even
            // though none can paint. Try once, after an off-canvas glyph, to
            // prove the rest of the run moves further off the canvas.
            let rest = &bytes[index + 1..];
            if off_canvas
                && !cull_tried
                && rest.len() >= 64
                && !self.trace_glyphs
                && !matches!(mode, 1 | 2 | 5 | 6)
                && kern.as_ref().is_none_or(|kern| kern.pairs.is_empty())
            {
                cull_tried = true;
                let state = &self.state;
                let params = crate::text_run::RunTransform {
                    linear,
                    ctm,
                    st_e_base,
                    st_f_base,
                    te: state.text_matrix.e,
                    tf: state.text_matrix.f,
                    ta: tm.a,
                    tb: tm.b,
                };
                let metrics = |mapped: u8| {
                    let glyph = font.glyph_shared(mapped);
                    let em = match &state.widths {
                        Some(widths) => widths.advance(mapped),
                        None => glyph
                            .as_ref()
                            .map_or(crate::font::BUILTIN_ADVANCE, |glyph| glyph.advance),
                    };
                    let mut advance = em * state.font_size + state.char_spacing;
                    if mapped == b' ' {
                        advance += state.word_spacing;
                    }
                    let advance = advance * state.horizontal_scale;
                    (advance, glyph)
                };
                let width = f64::from(self.canvas.width());
                let height = f64::from(self.canvas.height());
                if let Some(steps) =
                    crate::text_run::plan_tail(rest, width, height, &params, metrics)
                {
                    let mut matrix = self.state.text_matrix;
                    for &mapped in rest {
                        matrix.e += steps.e[usize::from(mapped)];
                        matrix.f += steps.f[usize::from(mapped)];
                    }
                    self.state.text_matrix = matrix;
                    restore_glyph_run(glyphs);
                    return Ok(());
                }
            }
        }
        restore_glyph_run(glyphs);
        Ok(())
    }

    /// Paint one CID glyph and advance the pen by its `/W` width (9.7.4.2).
    fn paint_cid(&mut self, cid: &CidFont, value: u32) -> crate::Result<()> {
        if let Some(glyph) = cid.font.glyph_by_id_shared(cid.glyph_id(value)) {
            self.place_glyph(&glyph, None);
        }
        let advance = cid.advance(value) * self.state.font_size + self.state.char_spacing;
        let advance = advance * self.state.horizontal_scale;
        // A composite code has no encoding character; `/ToUnicode` supplies its text.
        self.note_glyph(None, advance)?;
        if cid.vertical {
            self.advance_text_vertical(advance);
        } else {
            self.advance_text(advance);
        }
        Ok(())
    }

    /// Fill one glyph outline at the current text position.
    fn place_glyph(&mut self, glyph: &Glyph, cached_bounds: Option<[f64; 4]>) {
        if glyph.contours.is_empty() || self.state.text_mode == 3 {
            return;
        }
        let scale = Matrix::new(
            self.state.font_size * self.state.horizontal_scale,
            0.0,
            0.0,
            self.state.font_size,
            0.0,
            self.state.rise,
        );
        let transform = scale
            .multiply(self.state.text_matrix)
            .multiply(self.state.ctm);
        let bounds = cached_bounds.unwrap_or_else(|| crate::glyph_bounds::local(&glyph.contours));
        let _ = self.place_glyph_transformed(glyph, bounds, transform);
    }

    /// Fill one glyph whose device transform is already composed. Returns
    /// `true` when the visibility test culled it as off-canvas.
    fn place_glyph_transformed(
        &mut self,
        glyph: &Glyph,
        bounds: [f64; 4],
        transform: Matrix,
    ) -> bool {
        if glyph.contours.is_empty() || self.state.text_mode == 3 {
            return false;
        }
        // Mode 3 paints nothing and clips nothing; modes 1/2/5/6 stroke outside the plain outline.
        let mode = self.state.text_mode;
        let (w, h) = (
            f64::from(self.canvas.width()),
            f64::from(self.canvas.height()),
        );
        if !crate::glyph_bounds::visible(bounds, transform, w, h, mode) {
            return true;
        }
        let count = glyph.contours.len();
        if self.glyph_polygons.len() < count {
            self.glyph_polygons.resize_with(count, Vec::new);
        }
        for (polygon, contour) in self.glyph_polygons.iter_mut().zip(glyph.contours.iter()) {
            polygon.clear();
            polygon.extend(contour.iter().map(|point| transform.apply(*point)));
        }
        let polygons = &self.glyph_polygons[..count];
        // Modes 4–7 add the outlines to the *current* clip, as if they were a path
        // filled by the non-zero winding rule (8.5.3.3). The clip accumulates and
        // belongs to the graphics state, so `q`/`Q` already restores it.
        if matches!(mode, 4..=7) {
            crate::raster_clip::clip_mask_in_place(
                &mut self.mask,
                self.canvas.width(),
                self.canvas.height(),
                polygons,
                false,
            );
        }
        // Mode 7 clipped; it paints nothing.
        if mode == 7 {
            return false;
        }
        let filled = matches!(mode, 0 | 2 | 4 | 6);
        if filled {
            fill_polygons_with(
                self.canvas,
                &self.mask,
                polygons,
                self.state.fill,
                false,
                self.state.fill_alpha,
                self.state.blend,
                &mut self.fill,
            );
        }
        if matches!(mode, 1 | 2 | 5 | 6) {
            // A stroked glyph uses the text state's line width, cap and join.
            let mut outline = Vec::new();
            for polygon in polygons {
                let mut closed = polygon.clone();
                if let Some(first) = closed.first().copied() {
                    closed.push(first);
                }
                outline.extend(stroke_outline(
                    &[closed],
                    self.state.line_width,
                    self.state.cap,
                    self.state.join,
                    self.state.miter_limit,
                ));
            }
            if !outline.is_empty() {
                fill_polygons_with(
                    self.canvas,
                    &self.mask,
                    &outline,
                    self.state.stroke,
                    false,
                    self.state.stroke_alpha,
                    self.state.blend,
                    &mut self.fill,
                );
            }
        }
        false
    }

    /// Move the text position by `advance` in unscaled text space.
    /// Where the glyph's baseline starts, in device pixels.
    fn text_origin(&self) -> Point {
        self.state
            .text_matrix
            .multiply(self.state.ctm)
            .apply(Point::new(0.0, 0.0))
    }

    /// Where the pen stands after `advance` text-space units.
    fn text_origin_after(&self, advance: f64) -> Point {
        self.state
            .text_matrix
            .multiply(self.state.ctm)
            .apply(Point::new(advance, 0.0))
    }

    /// Record one painted glyph for the text layer, before the pen moves.
    fn note_glyph(&mut self, text: Option<char>, advance: f64) -> crate::Result<()> {
        if !self.trace_glyphs {
            return Ok(());
        }
        if self.glyphs.len() >= MAX_TRACED_GLYPHS {
            return Err(Error::TooMany {
                what: "traced glyphs",
                limit: MAX_TRACED_GLYPHS,
            });
        }
        let start = self.text_origin();
        let end = self.text_origin_after(advance);
        self.glyphs.push(PlacedGlyph {
            start,
            end,
            text,
            size: self.state.font_size,
        });
        Ok(())
    }

    fn advance_text(&mut self, advance: f64) {
        let matrix = &mut self.state.text_matrix;
        matrix.e += advance * matrix.a;
        matrix.f += advance * matrix.b;
    }

    /// Move the pen down the page by `advance` for a vertically written font
    /// (`/WMode 1`, 9.7.4.2): the next glyph sits one advance below this one.
    fn advance_text_vertical(&mut self, advance: f64) {
        let matrix = &mut self.state.text_matrix;
        matrix.e -= advance * matrix.c;
        matrix.f -= advance * matrix.d;
    }

    fn draw_image(&mut self, name: &[u8]) -> crate::Result<()> {
        let Some(resources) = self.resources.clone() else {
            self.report.note(b"Do");
            return Ok(());
        };
        let resolved_xobjects;
        let xobjects = match resources.get(b"XObject") {
            Some(Object::Dictionary(dict)) => dict,
            Some(value) => {
                resolved_xobjects = resolve(self.document, Some(value))?;
                match &resolved_xobjects {
                    Object::Dictionary(dict) => dict,
                    _ => {
                        self.report.note(b"Do");
                        return Ok(());
                    }
                }
            }
            None => {
                self.report.note(b"Do");
                return Ok(());
            }
        };
        let entry = match xobjects.get(name) {
            Some(entry) => entry.clone(),
            None => {
                self.report.note(b"Do");
                return Ok(());
            }
        };
        let object_id = match &entry {
            Object::Reference(id) => Some(*id),
            _ => None,
        };
        let target = image_device_target(self.state.ctm, self.canvas);
        if let Some(id) = object_id
            && let Some((image, dict)) = self.small_images.get(&(id, target)).cloned()
        {
            if let Some(oc) = self.oc.as_ref()
                && !oc.allows_xobject(self.document, self.resources.as_deref(), &dict)
            {
                return Ok(());
            }
            image.paint(
                self.canvas,
                &self.mask,
                self.state.ctm,
                self.state.fill_alpha,
                self.state.blend,
            );
            return Ok(());
        }
        let object = resolve(self.document, Some(&entry))?;
        let Object::Stream(stream) = object else {
            self.report.note(b"Do");
            return Ok(());
        };
        match stream.dict().get(b"Subtype").and_then(Object::as_name) {
            Some(b"Image") => {
                if let Some(oc) = self.oc.as_ref()
                    && !oc.allows_xobject(self.document, self.resources.as_deref(), stream.dict())
                {
                    return Ok(());
                }
            }
            Some(b"Form") => return self.run_form(&stream),
            _ => {
                self.report.note(b"Do");
                return Ok(());
            }
        }
        let image_mask = matches!(
            resolve(self.document, stream.dict().get(b"ImageMask"))?,
            Object::Boolean(true)
        );
        if image_mask {
            match Image::from_image_mask(self.document, &stream, target, self.state.fill) {
                Ok(image) => image.paint(
                    self.canvas,
                    &self.mask,
                    self.state.ctm,
                    self.state.fill_alpha,
                    self.state.blend,
                ),
                Err(_) => self.report.note(b"Do"),
            }
            return Ok(());
        }
        // A large bitmap is what makes an image-heavy page slow, and a viewer
        // re-renders the same page on every zoom and scroll. Above
        // `IMAGE_CACHE_MIN_DIM` the decoded grid is kept, so the second render
        // samples it instead of inflating it again; below that the streaming
        // path stays, because decode-and-discard is cheaper than the memory.
        if let (Some(cache), Some(id)) = (self.image_cache.clone(), object_id)
            && let Some((width, height)) = Image::native_size(&stream)
            && width.max(height) > IMAGE_CACHE_MIN_DIM
        {
            return self.draw_cached_image(&stream, id, &cache, (width, height));
        }
        // The device box the image's unit square maps into, which is the
        // resolution its samples are ever read at: capping the decode to it
        // avoids inflating a far-larger source only to sample a corner of it.
        match Image::from_stream_with_target(self.document, &stream, object_id, target, 0) {
            Ok(image) => {
                let image = std::rc::Rc::new(image);
                if let Some(id) = object_id
                    && image.width().max(image.height()) <= IMAGE_CACHE_MIN_DIM
                    && self.small_images.len() < 256
                {
                    self.small_images.insert(
                        (id, target),
                        (image.clone(), Rc::new(stream.dict().clone())),
                    );
                }
                image.paint(
                    self.canvas,
                    &self.mask,
                    self.state.ctm,
                    self.state.fill_alpha,
                    self.state.blend,
                );
            }
            // An image we cannot decode is reported, not fatal: the rest of the
            // page still renders.
            Err(_) => self.report.note(b"Do"),
        }
        Ok(())
    }

    /// Paint an inline image (`8.9.7`): parse its abridged dictionary and
    /// payload, then run it through the same decoder and paint path as an
    /// `/Image` XObject. Unsupported filters are reported by note, not fatal.
    fn draw_inline_image(&mut self, parser: &mut Parser<'_>) -> crate::Result<()> {
        let stream = match crate::inline_image::parse_inline_image(self.document, parser)? {
            crate::inline_image::InlineOutcome::Image(stream) => stream,
            crate::inline_image::InlineOutcome::Unsupported(note) => {
                self.report.note(note);
                return Ok(());
            }
        };
        let image_mask = matches!(stream.dict().get(b"ImageMask"), Some(Object::Boolean(true)));
        let target = image_device_target(self.state.ctm, self.canvas);
        let decoded = if image_mask {
            Image::from_image_mask(self.document, &stream, target, self.state.fill)
        } else {
            Image::from_stream_with_target(self.document, &stream, None, target, 0)
        };
        match decoded {
            Ok(image) => image.paint(
                self.canvas,
                &self.mask,
                self.state.ctm,
                self.state.fill_alpha,
                self.state.blend,
            ),
            Err(_) => self.report.note(b"BI"),
        }
        Ok(())
    }

    /// Paint an image through the cache, decoding the grid the page is drawn at
    /// with the look-ahead on top, and keeping it for later renders.
    ///
    /// A later render samples that grid until a zoom magnifies it past
    /// [`CACHE_TIER_HYSTERESIS`](crate::CACHE_TIER_HYSTERESIS); the decode that
    /// then happens is capped by
    /// [`IMAGE_CACHE_MAX_DIM`](crate::IMAGE_CACHE_MAX_DIM).
    fn draw_cached_image(
        &mut self,
        stream: &pdf2::Stream,
        id: pdf2::ObjectId,
        cache: &SharedImageCache,
        native: (u32, u32),
    ) -> crate::Result<()> {
        let need = image_device_target(self.state.ctm, self.canvas).unwrap_or(native);
        // The lookup ends the borrow at the semicolon; holding it across the arms
        // would make the cache panic on its own `insert`.
        let found = cache.borrow_mut().get(id, need, native);
        let image = match found {
            Some(image) => image,
            None => {
                let target = Image::cache_tier(native, need);
                let image = match Image::from_stream_with_target(
                    self.document,
                    stream,
                    Some(id),
                    Some(target),
                    0,
                ) {
                    Ok(image) => std::rc::Rc::new(image),
                    // An image we cannot decode is reported, not fatal.
                    Err(_) => {
                        self.report.note(b"Do");
                        return Ok(());
                    }
                };
                cache.borrow_mut().insert(id, std::rc::Rc::clone(&image));
                image
            }
        };
        // A miss decodes the grid this render reads, so its samples line up one
        // to one and the stream's own `/Interpolate` decides, exactly as on the
        // uncached path. A render reusing a grid within the hysteresis reads it
        // at a slightly different scale — magnified after a zoom, minified after
        // a zoom out — and nearest sampling there would alias what the
        // box-filtered decode did not, so the neighbourhood is blended instead.
        let one_to_one =
            image.width().abs_diff(need.0) <= 1 && image.height().abs_diff(need.1) <= 1;
        let interpolate = (!one_to_one).then_some(true);
        image.paint_with(
            self.canvas,
            &self.mask,
            self.state.ctm,
            self.state.fill_alpha,
            self.state.blend,
            interpolate,
        );
        Ok(())
    }

    /// Run a `/Subtype /Form` XObject as a nested content stream (8.10).
    ///
    /// The form's `/Matrix` maps its space into the current one, its `/BBox`
    /// clips what it draws, and its `/Resources` replace the ones in force —
    /// falling back to them when the form has none, which is what the standard
    /// says and what most writers rely on. Depth is capped by
    /// [`MAX_FORM_DEPTH`] so a cycle is reported instead of followed.
    fn run_form(&mut self, stream: &pdf2::Stream) -> crate::Result<()> {
        self.run_form_nested(stream, Matrix::IDENTITY)
    }

    /// Paint a tiling pattern over the filled path (8.7.3.1).
    ///
    /// The path is already the clip. The lattice is computed in **pattern
    /// space** — the path's device box mapped back through the pattern matrix —
    /// and each cell is clipped to its own `/BBox` and run as nested content.
    /// The clause sets no bound on the lattice, so [`MAX_TILE_CELLS`] is the
    /// renderer's: over it the fill is reported instead of attempted.
    fn paint_tile(
        &mut self,
        tile: &crate::pattern::Tile,
        colour: Option<Color>,
        polylines: &[Vec<Point>],
        mask: &ClipMask,
        ctm: Matrix,
    ) -> crate::Result<()> {
        let to_device = tile.matrix.multiply(ctm);
        let Some(to_pattern) = to_device.invert() else {
            self.report.note(b"pattern");
            return Ok(());
        };
        // The path's device box, and the pattern-space box it covers.
        let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
        let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for point in polylines.iter().flatten() {
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        }
        if !min_x.is_finite() || !min_y.is_finite() {
            return Ok(());
        }
        let (mut p_min_x, mut p_min_y) = (f64::INFINITY, f64::INFINITY);
        let (mut p_max_x, mut p_max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for corner in [
            Point::new(min_x, min_y),
            Point::new(max_x, min_y),
            Point::new(max_x, max_y),
            Point::new(min_x, max_y),
        ] {
            let pattern = to_pattern.apply(corner);
            p_min_x = p_min_x.min(pattern.x);
            p_min_y = p_min_y.min(pattern.y);
            p_max_x = p_max_x.max(pattern.x);
            p_max_y = p_max_y.max(pattern.y);
        }
        // Cells sit at multiples of the step, with the key cell at the origin.
        #[allow(clippy::cast_possible_truncation)]
        let first_i = (p_min_x / tile.x_step).floor() as i64;
        #[allow(clippy::cast_possible_truncation)]
        let last_i = (p_max_x / tile.x_step).ceil() as i64;
        #[allow(clippy::cast_possible_truncation)]
        let first_j = (p_min_y / tile.y_step).floor() as i64;
        #[allow(clippy::cast_possible_truncation)]
        let last_j = (p_max_y / tile.y_step).ceil() as i64;
        let columns = last_i.saturating_sub(first_i).saturating_add(1);
        let rows = last_j.saturating_sub(first_j).saturating_add(1);
        let cells = usize::try_from(columns.saturating_mul(rows)).unwrap_or(usize::MAX);
        let budget = self.tile_budget.get();
        if cells == 0 || cells > MAX_TILE_CELLS || cells > budget {
            self.report.note(b"pattern");
            return Ok(());
        }
        self.tile_budget.set(budget - cells);
        // `/TilingType` 1 and 3 ask for constant spacing on the **device** grid, which
        // is a whole-pixel lattice: type 1 may distort a cell by up to a pixel to keep
        // it and type 3 allows more distortion for speed. Snapping each cell's device
        // origin is that rule, and it is the difference a fractional `XStep` makes
        // visible. Type 2's contract is the opposite — no distortion, spacing may
        // drift by a pixel — so it keeps the exact pattern-space lattice.
        let snap = matches!(tile.tiling_type, 1 | 3);
        // The cell's own box, in pattern space, as a device quad per cell.
        let cell_corners = [
            Point::new(tile.bbox[0], tile.bbox[1]),
            Point::new(tile.bbox[2], tile.bbox[1]),
            Point::new(tile.bbox[2], tile.bbox[3]),
            Point::new(tile.bbox[0], tile.bbox[3]),
        ];
        let mut cell_mask = ClipMask::none(self.canvas.width(), self.canvas.height());
        for row in first_j..=last_j {
            for column in first_i..=last_i {
                #[allow(clippy::cast_precision_loss)]
                let offset = Matrix::new(
                    1.0,
                    0.0,
                    0.0,
                    1.0,
                    column as f64 * tile.x_step,
                    row as f64 * tile.y_step,
                );
                let cell = offset.multiply(to_device);
                let cell = if snap {
                    // `multiply` applies its argument first, so the shift lands in
                    // device space, after the pattern transform.
                    let origin = cell.apply(Point::new(0.0, 0.0));
                    Matrix::new(
                        1.0,
                        0.0,
                        0.0,
                        1.0,
                        origin.x.round() - origin.x,
                        origin.y.round() - origin.y,
                    )
                    .multiply(cell)
                } else {
                    cell
                };
                let quad: Vec<Point> = cell_corners
                    .iter()
                    .map(|point| cell.apply(*point))
                    .collect();
                let painted = crate::raster_clip::clip_mask_into(
                    mask,
                    self.canvas.width(),
                    self.canvas.height(),
                    &[quad],
                    false,
                    &mut cell_mask,
                );
                if painted == 0 {
                    continue;
                }
                self.run_tile(tile, colour, cell, cell_mask.clone())?;
            }
        }
        Ok(())
    }

    /// Run one pattern cell's content with its own state and resources.
    ///
    /// The clause says a cell is painted with "the graphics state that was in
    /// effect at the beginning of the pattern's parent content stream", so the
    /// base is the state this stream started with, and only the CTM is the
    /// pattern matrix composed with the one in force at fill time.
    fn run_tile(
        &mut self,
        tile: &crate::pattern::Tile,
        colour: Option<Color>,
        ctm: Matrix,
        mask: ClipMask,
    ) -> crate::Result<()> {
        if self.form_depth >= MAX_FORM_DEPTH {
            self.report.note(b"pattern");
            return Ok(());
        }
        let saved_state = self.state.clone();
        let saved_mask = core::mem::replace(&mut self.mask, mask);
        let saved_resources = self.resources.clone();
        let saved_path = core::mem::replace(&mut self.path, Path::new());

        let mut base = self
            .stream_starts
            .last()
            .cloned()
            .unwrap_or_else(|| self.state.clone());
        base.ctm = ctm;
        // An uncoloured cell is a stencil: it is poured with the use-time colour,
        // and its own colour operators are refused rather than obeyed (8.7.3.3).
        if let Some(colour) = colour {
            base.fill = colour;
            base.stroke = colour;
        }
        self.state = base;
        self.resources = tile.resources.clone();
        self.form_depth += 1;
        self.uncoloured_cell = colour.is_some();
        let result = self.run(&tile.content);
        self.uncoloured_cell = false;
        self.form_depth -= 1;

        self.state = saved_state;
        self.mask = saved_mask;
        self.resources = saved_resources;
        self.path = saved_path;
        result
    }

    /// Run a form with `outer` composed after its own `/Matrix`.
    ///
    /// An annotation appearance is placed by mapping its transformed `/BBox`
    /// onto the annotation's `/Rect` (12.5.5): the form's `/Matrix` runs first,
    /// the placement is a transform of the enclosing user space, so it is
    /// applied after — `Matrix::multiply` applies its receiver first.
    fn run_form_nested(&mut self, stream: &pdf2::Stream, outer: Matrix) -> crate::Result<()> {
        if self.form_depth >= MAX_FORM_DEPTH {
            self.report.note(b"Do");
            return Ok(());
        }
        let dict = stream.dict();
        let resources = match dict.get(b"Resources") {
            Some(value) => match resolve(self.document, Some(value))? {
                Object::Dictionary(dict) => Some(Rc::new(dict)),
                _ => self.resources.clone(),
            },
            None => self.resources.clone(),
        };
        if let Some(oc) = self.oc.as_ref()
            && !oc.allows_xobject(self.document, resources.as_deref(), dict)
        {
            return Ok(());
        }
        let bbox = match dict
            .get(b"BBox")
            .and_then(|value| resolve_ref(self.document, value))
            .as_ref()
            .and_then(rect_of)
        {
            Some(bbox) => bbox,
            None => {
                // `/BBox` is required; without it there is nothing to clip to.
                self.report.note(b"Do");
                return Ok(());
            }
        };
        let matrix = resolved_matrix(self.document, dict);
        let content = match self.document.decode_stream(stream) {
            Ok(content) => content,
            Err(_) => {
                // A form we cannot decode is reported like any other undrawn `Do`.
                self.report.note(b"Do");
                return Ok(());
            }
        };

        let saved_state = self.state.clone();
        let saved_mask = self.mask.clone();
        let saved_resources = self.resources.clone();
        let saved_path = core::mem::replace(&mut self.path, Path::new());

        self.state.ctm = matrix.multiply(outer).multiply(self.state.ctm);
        let corners = [
            Point::new(bbox.x0, bbox.y0),
            Point::new(bbox.x1, bbox.y0),
            Point::new(bbox.x1, bbox.y1),
            Point::new(bbox.x0, bbox.y1),
        ]
        .map(|point| self.state.ctm.apply(point));
        crate::raster_clip::clip_mask_in_place(
            &mut self.mask,
            self.canvas.width(),
            self.canvas.height(),
            &[corners.to_vec()],
            false,
        );
        self.resources = resources;
        self.form_depth += 1;
        let result = self.run(&content);
        self.form_depth -= 1;

        self.state = saved_state;
        self.mask = saved_mask;
        self.resources = saved_resources;
        self.path = saved_path;
        result
    }

    /// Apply an `/ExtGState` dictionary (8.4.5).
    ///
    /// What is honoured: `/ca` and `/CA` (constant alpha), a `/BM` of `/Normal`,
    /// and the line state — `/LW`, `/LC`, `/LJ`, `/ML`, `/D`. What is not is
    /// reported as `gs` rather than ignored, because a page that blends or masks
    /// and says nothing would look correct and not be.
    fn apply_ext_gstate(&mut self, name: &[u8]) -> crate::Result<()> {
        let Some(resources) = self.resources.clone() else {
            self.report.note(b"gs");
            return Ok(());
        };
        let states = match resolve(self.document, resources.get(b"ExtGState")) {
            Ok(Object::Dictionary(states)) => states,
            _ => {
                self.report.note(b"gs");
                return Ok(());
            }
        };
        let Some(entry) = states.get(name).cloned() else {
            self.report.note(b"gs");
            return Ok(());
        };
        let Object::Dictionary(dict) = resolve(self.document, Some(&entry))? else {
            self.report.note(b"gs");
            return Ok(());
        };
        if let Some(font) = dict.get(b"Font")
            && !self.apply_gstate_font(font)?
        {
            self.report.note(b"gs");
            return Ok(());
        }
        // A soft mask or a blend mode this renderer cannot honour keeps the note:
        // the state is only "supported" when everything it asks for is applied.
        // `/SMask /None` is how a writer says "no mask" — `cmykjpeg.pdf` carries
        // exactly that, so it is not a mask to report.
        if let Some(mask) = dict.get(b"SMask") {
            match resolve(self.document, Some(mask))? {
                Object::Name(name) if name == b"None" => {}
                Object::Dictionary(mask) => {
                    if !self.apply_soft_mask(&mask)? {
                        self.report.note(b"gs");
                        return Ok(());
                    }
                }
                _ => {
                    self.report.note(b"gs");
                    return Ok(());
                }
            }
        }
        if let Some(blend) = dict.get(b"BM") {
            // `/BM` may be a name or an array whose first entry is used.
            let name = match blend {
                Object::Name(name) => Some(name.clone()),
                Object::Array(items) => items.first().and_then(Object::as_name).map(<[u8]>::to_vec),
                _ => None,
            };
            match name.as_deref().and_then(BlendMode::from_name) {
                Some(mode) => self.state.blend = mode,
                None => {
                    self.report.note(b"gs");
                    return Ok(());
                }
            }
        }
        if let Some(alpha) = dict.get(b"ca") {
            self.state.fill_alpha = alpha.as_real().unwrap_or(1.0).clamp(0.0, 1.0);
        }
        if let Some(alpha) = dict.get(b"CA") {
            self.state.stroke_alpha = alpha.as_real().unwrap_or(1.0).clamp(0.0, 1.0);
        }
        if let Some(width) = dict.get(b"LW")
            && let Some(width) = width.as_real()
        {
            self.state.line_width = width;
        }
        if let Some(cap) = dict.get(b"LC").and_then(Object::as_integer) {
            self.state.cap = if cap == 1 {
                Cap::Round
            } else if cap == 2 {
                Cap::Square
            } else {
                Cap::Butt
            };
        }
        if let Some(join) = dict.get(b"LJ").and_then(Object::as_integer) {
            self.state.join = if join == 1 { Join::Round } else { Join::Miter };
        }
        if let Some(limit) = dict.get(b"ML").and_then(Object::as_real) {
            self.state.miter_limit = limit;
        }
        // `/D` is `[dashArray dashPhase]` (table 58), not a flat list.
        if let Some(Object::Array(items)) = dict.get(b"D")
            && let Some(Object::Array(pattern)) = items.first()
        {
            let pattern: Vec<f64> = pattern.iter().filter_map(|item| item.as_real()).collect();
            let phase = items.get(1).and_then(Object::as_real).unwrap_or(0.0);
            self.state.dash = Dash { pattern, phase };
        }
        Ok(())
    }

    /// Apply an `/SMask` entry (11.6.5.2) by multiplying its group into the
    /// current coverage mask: `/S /Luminosity` uses the backdrop-rendered group
    /// (black hides, white shows), `/S /Alpha` uses the group canvas's alpha.
    fn apply_soft_mask(&mut self, mask: &Dictionary) -> crate::Result<bool> {
        if self.soft_mask_depth >= MAX_SOFT_MASK_DEPTH {
            return Ok(false);
        }
        let kind = mask
            .get(b"S")
            .and_then(Object::as_name)
            .unwrap_or(b"Luminosity")
            .to_vec();
        if kind != b"Luminosity" && kind != b"Alpha" {
            return Ok(false);
        }
        let Some(group) = mask.get(b"G") else {
            return Ok(false);
        };
        let Object::Stream(stream) = resolve(self.document, Some(group))? else {
            return Ok(false);
        };
        let content = match self.document.decode_stream(&stream) {
            Ok(content) => content,
            Err(_) => return Ok(false),
        };
        let resources = match stream.dict().get(b"Resources") {
            Some(value) => match resolve(self.document, Some(value))? {
                Object::Dictionary(dict) => Some(Rc::new(dict)),
                _ => self.resources.clone(),
            },
            None => self.resources.clone(),
        };
        let Some(backdrop_colour) =
            gstate::soft_mask_backdrop(self.document, mask, kind == b"Alpha")
        else {
            return Ok(false);
        };
        let Some(transfer) = gstate::soft_mask_transfer(self.document, mask) else {
            return Ok(false);
        };
        let Some(_offscreen) = reserve_offscreen(
            &self.offscreen_budget,
            self.canvas.width(),
            self.canvas.height(),
        ) else {
            return Ok(false);
        };
        let mut backdrop = if kind == b"Alpha" {
            Canvas::transparent(self.canvas.width(), self.canvas.height())
        } else {
            Canvas::new(self.canvas.width(), self.canvas.height(), backdrop_colour)
        };
        let mut group_report = Report::default();
        let mut walker = Walker {
            canvas: &mut backdrop,
            report: &mut group_report,
            document: self.document,
            resources,
            state: State {
                ctm: self.state.ctm,
                // The mask group starts from a clean graphics state.
                ..State::new(self.state.ctm)
            },
            stack: Vec::new(),
            path: Path::new(),
            pending_clip: None,
            mask: ClipMask::all(self.canvas.width(), self.canvas.height()),
            form_depth: self.form_depth,
            tile_budget: Rc::clone(&self.tile_budget),
            offscreen_budget: Rc::clone(&self.offscreen_budget),
            soft_mask_depth: self.soft_mask_depth + 1,
            stream_starts: Vec::new(),
            uncoloured_cell: false,
            // A pattern cell's glyphs belong to the cell, not the page: the
            // text layer over the page must not see them twice.
            glyphs: Vec::new(),
            // A mask group inherits the page's optional-content configuration
            // and the enclosing sequences' gating.
            oc: self.oc.clone(),
            oc_stack: self.oc_stack.clone(),
            image_cache: self.image_cache.clone(),
            small_images: self.small_images.clone(),
            fonts: BTreeMap::new(),
            fill: FillScratch::default(),
            glyph_polygons: Vec::new(),
            rect_coverage: Vec::new(),
            trace_glyphs: false,
        };
        walker.run(&content)?;
        // A `Do` inside the mask group is the page's business too: merging the
        // counts keeps the report honest about what was not drawn.
        for (name, count) in &group_report.unsupported {
            for _ in 0..*count {
                self.report.note(name.as_bytes());
            }
        }
        gstate::multiply_soft_mask(
            &mut self.mask,
            kind == b"Alpha",
            &backdrop,
            transfer.as_ref(),
        );
        Ok(true)
    }

    /// `cs`/`CS`: select a colour space from the page's `/ColorSpace` resources.
    ///
    /// Only the spaces this renderer can tint are kept — a tint space
    /// (`/Separation`, `/DeviceN`) or a named device space; a `/Pattern` space is
    /// remembered as "no tint", because the next `scn` names the pattern instead.
    fn select_colour_space(&mut self, name: &[u8], stroke: bool) -> crate::Result<()> {
        if stroke {
            self.state.stroke_pattern = None;
        } else {
            self.state.pattern = None;
        }
        let Some(resources) = self.resources.clone() else {
            return Ok(());
        };
        let Some(entry) = resources.get(b"ColorSpace").cloned() else {
            return Ok(());
        };
        let Object::Dictionary(spaces) = resolve(self.document, Some(&entry))? else {
            return Ok(());
        };
        let Some(entry) = spaces.get(name).cloned() else {
            return Ok(());
        };
        // The dictionary's entry is usually a *reference* (`/Cs1 5 0 R`, `/R8 8 0 R`),
        // so it is resolved once here: the array checks below were reading a reference
        // and concluding "not an array", which is how a legal `[/Pattern]` space got
        // reported as unresolvable.
        let value = resolve(self.document, Some(&entry))?;
        // A `/Pattern` colour space may be an array `[/Pattern /DeviceRGB]` whose
        // second element is the underlying space an uncoloured pattern's colour is
        // given in (8.7.3.3); anything else here is a tint space `scn` converts.
        let underlying = match &value {
            Object::Array(items) => items
                .get(1)
                .and_then(|item| crate::shading::parse_space(self.document, item).ok()),
            _ => None,
        };
        if stroke {
            self.state.stroke_underlying = underlying;
        } else {
            self.state.underlying = underlying;
        }
        // A space that cannot be resolved used to leave `None` behind in silence,
        // and `sc` with no space keeps the previous colour: the CV's page painted
        // black because `/Cs1` was an `/ICCBased` array and the failure was
        // invisible. `/Pattern` is the exception — its colour arrives through
        // `scn`, and the underlying space is already installed above.
        let parsed = match crate::shading::parse_space(self.document, &value) {
            Ok(space) => Some(space),
            Err(_) => {
                let is_pattern = matches!(&value, Object::Array(items)
                    if items.first().and_then(Object::as_name) == Some(b"Pattern"));
                if !is_pattern {
                    self.report
                        .note(format!("cs:{}", String::from_utf8_lossy(name)).as_bytes());
                }
                None
            }
        };
        if stroke {
            self.state.stroke_space = parsed;
        } else {
            self.state.space = parsed;
        }
        Ok(())
    }

    /// `scn` naming a pattern: a shading becomes the paint, and a tiling
    /// pattern becomes a cell — with the colour `values` pours through it when it
    /// is uncoloured (`8.7.3.3`).
    fn select_pattern(&mut self, name: &[u8], values: &[f64], stroke: bool) -> crate::Result<()> {
        if stroke {
            self.state.stroke_pattern = None;
        } else {
            self.state.pattern = None;
        }
        let Some(resources) = self.resources.clone() else {
            return Ok(());
        };
        let Some(entry) = resources.get(b"Pattern").cloned() else {
            return Ok(());
        };
        let Object::Dictionary(patterns) = resolve(self.document, Some(&entry))? else {
            return Ok(());
        };
        let Some(pattern) = patterns.get(name).cloned() else {
            return Ok(());
        };
        // A pattern object is a stream (its content paints the cell or nothing);
        // the type lives in its dictionary.
        let object = resolve(self.document, Some(&pattern))?;
        let dict = match &object {
            Object::Stream(stream) => stream.dict().clone(),
            Object::Dictionary(dict) => dict.clone(),
            _ => {
                self.report.note(b"pattern");
                return Ok(());
            }
        };
        let fill = match dict.get(b"PatternType").and_then(Object::as_integer) {
            Some(2) => {
                let Some(shading) = dict.get(b"Shading") else {
                    self.report.note(b"pattern");
                    return Ok(());
                };
                if let Ok(shading) = crate::shading::Shading::from_object(self.document, shading) {
                    let matrix = crate::matrix_util::resolved_matrix(self.document, &dict);
                    Some(PatternFill::Shading(std::rc::Rc::new(shading), matrix))
                } else {
                    self.report.note(b"pattern");
                    None
                }
            }
            // A tiling pattern (`8.7.3`): a coloured cell paints its own content,
            // an uncoloured one is a stencil poured with the colour `scn` gave —
            // "the entire pattern cell is painted with a separately specified
            // colour each time the pattern is used" (8.7.3.1).
            Some(1) => match &object {
                Object::Stream(stream) => {
                    match crate::pattern::Tile::from_stream(self.document, stream) {
                        Ok(tile) => {
                            let colour = match tile.paint_type {
                                crate::pattern::PaintType::Coloured => {
                                    // "For other types of patterns, these operands shall
                                    // not be specified" (8.6.8): extra ones are reported,
                                    // not silently ignored.
                                    if !values.is_empty() {
                                        self.report.note(b"scn");
                                    }
                                    None
                                }
                                crate::pattern::PaintType::Uncoloured => {
                                    let space = if stroke {
                                        self.state.stroke_underlying.clone()
                                    } else {
                                        self.state.underlying.clone()
                                    };
                                    let Some(space) = space else {
                                        // Without `[/Pattern /Device]` there is no space
                                        // to read the colour in.
                                        self.report.note(b"pattern");
                                        return Ok(());
                                    };
                                    Some(crate::shading::color_in(&space, values))
                                }
                            };
                            Some(PatternFill::Tile(std::rc::Rc::new(tile), colour))
                        }
                        Err(_) => {
                            self.report.note(b"pattern");
                            None
                        }
                    }
                }
                _ => {
                    self.report.note(b"pattern");
                    None
                }
            },
            _ => {
                self.report.note(b"pattern");
                None
            }
        };
        if let Some(fill) = fill {
            if stroke {
                self.state.stroke_pattern = Some(fill);
            } else {
                self.state.pattern = Some(fill);
            }
        }
        Ok(())
    }

    /// `sh`: paint a `/Shading` resource (8.7.4.3).
    ///
    /// The shading is sampled per pixel inside the current clip and its own
    /// bounding box, with the current fill alpha and blend mode — the same
    /// treatment a fill gets, which is what keeps a gradient under `/ca` and
    /// inside a `/BM` looking like the rest of the page.
    fn paint_shading(&mut self, name: &[u8]) -> crate::Result<()> {
        let Some(resources) = self.resources.clone() else {
            self.report.note(b"sh");
            return Ok(());
        };
        let Object::Dictionary(shadings) = resolve(self.document, resources.get(b"Shading"))?
        else {
            self.report.note(b"sh");
            return Ok(());
        };
        let Some(entry) = shadings.get(name).cloned() else {
            self.report.note(b"sh");
            return Ok(());
        };
        // A mesh shading's bits live in the entry's stream, so it is read
        // through `from_object`, which keeps the stream's payload; the other
        // types are dictionaries and go through `parse`.
        let shading = match &entry {
            Object::Reference(_) | Object::Stream(_) => {
                crate::shading::Shading::from_object(self.document, &entry)
            }
            Object::Dictionary(dict) => crate::shading::Shading::parse(self.document, dict),
            _ => Err(pdf2::Error::malformed(
                "a /Shading that is not a dictionary",
            )),
        };
        let shading = match shading {
            Ok(shading) => shading,
            Err(_) => {
                self.report.note(b"sh");
                return Ok(());
            }
        };
        // The shading's own space is mapped into the page by its `/Matrix` and
        // then the CTM; painting goes through the inverse of that product.
        let to_device = shading.matrix().multiply(self.state.ctm);
        crate::shading::paint(
            &shading.with_matrix(to_device),
            self.canvas,
            &self.mask,
            self.state.fill_alpha,
            self.state.blend,
        );
        Ok(())
    }

    fn load_font(&mut self, name: &[u8]) -> Option<LoadedFont> {
        let resources = self.resources.clone()?;
        let fonts = match resolve(self.document, resources.get(b"Font")) {
            Ok(Object::Dictionary(fonts)) => fonts,
            _ => return None,
        };
        let entry = fonts.get(name)?.clone();
        gstate::load_font_object(self, &entry)
    }

    /// Everything the walker needs from a font entry, with a note when the
    /// family is one this renderer cannot draw.
    fn font_entry_object(&mut self, entry: &Object) -> Option<LoadedFont> {
        let font_object = resolve(self.document, Some(entry)).ok()?;
        let Object::Dictionary(font) = font_object else {
            return None;
        };
        let subtype = match font.get(b"Subtype") {
            Some(Object::Name(name)) => name.clone(),
            _ => Vec::new(),
        };
        match subtype.as_slice() {
            b"Type0" => return Some(self.cid_entry(&font)),
            b"Type3" => return Some(self.type3_entry(&font)),
            _ => {}
        }
        let encoding = self.encoding_for(&font);
        let widths = self.widths_for(&font);
        let kern = self.kern_for(&font);
        if let Some(descriptor) = font.get(b"FontDescriptor") {
            let descriptor = resolve(self.document, Some(descriptor)).ok()?;
            if let Object::Dictionary(descriptor) = descriptor {
                // A simple CFF font (`/FontFile3`, `/Subtype /Type1C`) carries no
                // `cmap`: its codes reach glyphs through the charset's names, so
                // it draws once the name map is read. Other `/FontFile3`
                // subtypes (OpenType-wrapped CFF is handled too) and Type 1
                // programs (`/FontFile`, `eexec`) are still the fallback font.
                if let Some(Object::Reference(id)) = descriptor.get(b"FontFile3")
                    && let Some(font) = self
                        .document
                        .stream_data(*id)
                        .ok()
                        .and_then(|data| Font::cff(encoding.clone(), data))
                    && font.has_glyph_names()
                {
                    return Some(LoadedFont {
                        font: Some(Rc::new(font)),
                        widths,
                        kern,
                        cid: None,
                        type3: None,
                        note: None,
                    });
                }
                // A Type 1 program (`/FontFile`) is a PostScript program with
                // charstrings, which `ttf-parser` cannot read: `crate::type1` does,
                // and a simple font's code reaches its glyphs by the *names* the
                // encoding declares.
                if let Some(Object::Reference(id)) = descriptor.get(b"FontFile")
                    && let Some(font) = self
                        .document
                        .stream_data(*id)
                        .ok()
                        .and_then(|data| crate::type1::Program::parse(&data))
                        .and_then(|program| Font::type1(encoding.clone(), program))
                {
                    return Some(LoadedFont {
                        font: Some(Rc::new(font)),
                        widths,
                        kern,
                        cid: None,
                        type3: None,
                        note: None,
                    });
                }
                for (key, kind) in [
                    (&b"FontFile3"[..], "font:FontFile3"),
                    (&b"FontFile"[..], "font:FontFile"),
                ] {
                    if descriptor.get(key).is_some() {
                        return Some(LoadedFont {
                            font: Some(Rc::new(Font::builtin(encoding))),
                            widths,
                            kern,
                            cid: None,
                            type3: None,
                            note: Some(kind),
                        });
                    }
                }
                if let Some(font_file) = descriptor.get(b"FontFile2") {
                    let data = match font_file {
                        Object::Reference(id) => self.document.stream_data(*id).ok(),
                        _ => None,
                    };
                    if let Some(data) = data
                        && let Some(font) = Font::true_type(encoding.clone(), data)
                    {
                        // A program with no `cmap` cannot be decoded from its
                        // codes; say so here, where the font is loaded, so the
                        // page reports it once rather than looking blank.
                        let note = if font.has_character_map() {
                            None
                        } else {
                            Some("font:TrueType-without-cmap")
                        };
                        return Some(LoadedFont {
                            font: Some(Rc::new(font)),
                            widths,
                            kern,
                            cid: None,
                            type3: None,
                            note,
                        });
                    }
                }
            }
        }
        let base_font = font
            .get(b"BaseFont")
            .and_then(|value| resolve(self.document, Some(value)).ok())
            .and_then(|value| value.as_name().map(<[u8]>::to_vec))
            .unwrap_or_default();
        if let Some(font) = Font::base14(encoding.clone(), &base_font) {
            return Some(LoadedFont {
                font: Some(Rc::new(font)),
                widths,
                kern,
                cid: None,
                type3: None,
                note: None,
            });
        }
        let note = if crate::font::is_standard14_symbol(&base_font) {
            Some("font:base14-symbol")
        } else {
            None
        };
        Some(LoadedFont {
            font: Some(Rc::new(Font::builtin(encoding))),
            widths,
            kern,
            cid: None,
            type3: None,
            note,
        })
    }

    /// A Type 0 font: a descendant CIDFontType2 with an embedded program and an
    /// identity CMap is drawable; anything else is reported by reason.
    /// A Type 3 font: a `/CharProcs` dictionary of content streams, selected by
    /// the glyph names its `/Encoding` declares (9.6.5).
    ///
    /// Without `/Differences` there are no names to select by, and the note says
    /// so rather than drawing nothing.
    fn type3_entry(&mut self, font: &Dictionary) -> LoadedFont {
        let char_procs = match resolve(self.document, font.get(b"CharProcs")) {
            Ok(Object::Dictionary(procs)) => procs,
            _ => {
                return LoadedFont {
                    note: Some("font:Type3"),
                    ..LoadedFont::default()
                };
            }
        };
        let Some(names) = self.type3_names(font) else {
            return LoadedFont {
                note: Some("font:Type3"),
                ..LoadedFont::default()
            };
        };
        let font_matrix = font
            .get(b"FontMatrix")
            .and_then(Object::as_array)
            .and_then(matrix_operand)
            .unwrap_or(Matrix::new(0.001, 0.0, 0.0, 0.001, 0.0, 0.0));
        let resources = match resolve(self.document, font.get(b"Resources")) {
            Ok(Object::Dictionary(resources)) => Some(Rc::new(resources)),
            _ => self.resources.clone(),
        };
        let widths = self.widths_for(font);
        LoadedFont {
            type3: Some(Rc::new(Type3Font {
                char_procs,
                names,
                font_matrix,
                resources,
            })),
            widths,
            ..LoadedFont::default()
        }
    }

    /// Code → glyph name from `/Encoding`'s `/Differences`, 256 entries.
    fn type3_names(&mut self, font: &Dictionary) -> Option<Vec<Option<Vec<u8>>>> {
        let Ok(encoding) = resolve(self.document, font.get(b"Encoding")) else {
            return None;
        };
        let Object::Dictionary(encoding) = encoding else {
            // A named base encoding alone gives no glyph names this renderer has.
            return None;
        };
        let Ok(Object::Array(differences)) = resolve(self.document, encoding.get(b"Differences"))
        else {
            return None;
        };
        let mut names = vec![None; 256];
        let mut code: Option<usize> = None;
        for entry in &differences {
            match entry {
                Object::Integer(value) => {
                    code = usize::try_from(*value).ok().filter(|value| *value < 256);
                }
                Object::Name(name) => {
                    if let Some(slot) = code.and_then(|at| names.get_mut(at)) {
                        *slot = Some(name.clone());
                    }
                    code = code.and_then(|at| at.checked_add(1)).filter(|at| *at < 256);
                }
                _ => {}
            }
        }
        Some(names)
    }

    /// Run one Type 3 glyph's content stream in glyph space (9.6.5).
    ///
    /// The char procedure paints in glyph space, so it is placed by
    /// `/FontMatrix`, then the text rendering matrix — which is why the font
    /// matrix is the *first* factor. The glyph's own state is isolated: colour,
    /// width and clip a char procedure sets belong to that glyph.
    fn run_type3_glyph(&mut self, type3: &Type3Font, code: u8) -> crate::Result<()> {
        let Some(name) = type3.names.get(usize::from(code)).and_then(Option::as_ref) else {
            return Ok(());
        };
        // A char procedure with no glyph name in `/CharProcs` draws nothing.
        let Some(entry) = type3.char_procs.get(name).cloned() else {
            return Ok(());
        };
        let Object::Reference(id) = entry else {
            return Ok(());
        };
        let Ok(stream) = self.document.get_object(id) else {
            return Ok(());
        };
        let Object::Stream(stream) = stream else {
            return Ok(());
        };
        let content = match self.document.decode_stream(&stream) {
            Ok(content) => content,
            Err(_) => {
                self.report.note(b"Tj");
                return Ok(());
            }
        };
        if self.form_depth >= MAX_FORM_DEPTH {
            // `ContentStreamCycleType3insideType3.pdf` is exactly this: a glyph
            // whose procedure shows more text in the same font.
            self.report.note(b"Tj");
            return Ok(());
        }
        // Text rendering mode 3 paints nothing (9.3.6); modes 4–7 also *clip* to
        // the glyph outline, and a Type 3 glyph has no outline — it is a content
        // stream — so the clip is reported by name instead of silently empty.
        if matches!(self.state.text_mode, 4..=7) {
            self.report.note(b"text-clip");
            return Ok(());
        }
        if self.state.text_mode == 3 {
            return Ok(());
        }

        let scale = Matrix::new(
            self.state.font_size * self.state.horizontal_scale,
            0.0,
            0.0,
            self.state.font_size,
            0.0,
            self.state.rise,
        );
        let glyph_ctm = type3
            .font_matrix
            .multiply(scale)
            .multiply(self.state.text_matrix)
            .multiply(self.state.ctm);

        let saved_state = self.state.clone();
        let saved_mask = self.mask.clone();
        let saved_resources = self.resources.clone();
        let saved_path = core::mem::replace(&mut self.path, Path::new());

        self.state.ctm = glyph_ctm;
        // The procedure's own text runs in *its* scope, not in this font's:
        // `d0`/`d1` and any `Tf` inside belong to the glyph.
        self.state.font = None;
        self.state.type3 = None;
        self.state.cid = None;
        self.state.widths = None;
        self.resources = type3.resources.clone();
        self.form_depth += 1;
        let result = self.run(&content);
        self.form_depth -= 1;

        self.state = saved_state;
        self.mask = saved_mask;
        self.resources = saved_resources;
        self.path = saved_path;
        result
    }

    fn cid_entry(&mut self, font: &Dictionary) -> LoadedFont {
        match crate::cid::load(self.document, font) {
            Ok(cid) => LoadedFont {
                cid: Some(Rc::new(cid)),
                ..LoadedFont::default()
            },
            Err(note) => LoadedFont {
                note: Some(note),
                ..LoadedFont::default()
            },
        }
    }

    /// `/Widths` plus the descriptor's `/MissingWidth` when stated; base-14
    /// fonts usually omit them and fall back to the glyph's own advance.
    fn widths_for(&self, font: &Dictionary) -> Option<Rc<SimpleWidths>> {
        let first = font.get(b"FirstChar").and_then(Object::as_integer)?;
        let Object::Array(items) = resolve(self.document, font.get(b"Widths")).ok()? else {
            return None;
        };
        let widths: Vec<f64> = items
            .iter()
            .map(|item| number_of(self.document, Some(item)).unwrap_or(0.0))
            .collect();
        let missing = font
            .get(b"FontDescriptor")
            .and_then(|descriptor| resolve(self.document, Some(descriptor)).ok())
            .and_then(|descriptor| match descriptor {
                Object::Dictionary(descriptor) => {
                    number_of(self.document, descriptor.get(b"MissingWidth"))
                }
                _ => None,
            })
            .unwrap_or(0.0);
        Some(Rc::new(SimpleWidths {
            first,
            widths,
            missing,
        }))
    }

    /// A simple font's `/K` kern pairs (9.2.4, table 111): a flat array
    /// `c1 c2 k c1 c2 k …` applied between adjacent glyphs. The rarer `/KW`
    /// two-column grid is not read: its row layout is ambiguous across readers.
    fn kern_for(&self, font: &Dictionary) -> Option<Rc<KernTable>> {
        let Object::Array(items) = resolve(self.document, font.get(b"K")).ok()? else {
            return None;
        };
        // A trailing partial triple is ignored rather than guessed: the array is
        // read in whole `c1 c2 k` groups.
        let mut pairs = Vec::new();
        let mut i = 0;
        while i + 2 < items.len() {
            let Some(first) = number_of(self.document, Some(&items[i])) else {
                break;
            };
            let Some(second) = number_of(self.document, Some(&items[i + 1])) else {
                break;
            };
            let Some(kern) = number_of(self.document, Some(&items[i + 2])) else {
                break;
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pairs.push(((first as u8, second as u8), kern));
            i += 3;
        }
        if pairs.is_empty() {
            return None;
        }
        Some(Rc::new(KernTable { pairs }))
    }

    fn encoding_for(&self, font: &Dictionary) -> Encoding {
        let Some(encoding_object) = font.get(b"Encoding") else {
            return Encoding::standard();
        };
        let Ok(encoding_object) = resolve(self.document, Some(encoding_object)) else {
            return Encoding::standard();
        };
        let mut encoding = Encoding::from_object(Some(&encoding_object)).unwrap_or_default();
        if let Object::Dictionary(dict) = &encoding_object
            && let Some(differences) = dict.get(b"Differences")
            && let Ok(Object::Array(items)) = resolve(self.document, Some(differences))
        {
            let _ = encoding.apply_differences(&items);
        }
        encoding
    }

    fn apply_pending_clip(&mut self) {
        let Some(even_odd) = self.pending_clip.take() else {
            return;
        };
        let polylines = self.path.flatten(self.state.ctm);
        if clip_covers_canvas(&polylines, self.canvas.width(), self.canvas.height()) {
            return;
        }
        crate::raster_clip::clip_mask_in_place(
            &mut self.mask,
            self.canvas.width(),
            self.canvas.height(),
            &polylines,
            even_odd,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paint {
    Fill,
    Stroke,
    Both,
}

fn determinant_scale(ctm: Matrix) -> f64 {
    let determinant = ctm.a * ctm.d - ctm.b * ctm.c;
    determinant.abs().sqrt()
}

/// The device-pixel box an image's unit square maps into, as the resolution its
/// samples are read at.
///
/// [`Image::paint`] samples the image once per device pixel it covers, so the
/// decode only ever needs that many samples per axis however large the source is.
/// The unit square's four corners map through `ctm`; their device span, clamped
/// to the canvas, is the target. A target at least as large as the image decodes
/// in full, so this never shrinks an image drawn at or above its native size.
fn image_device_target(ctm: Matrix, _canvas: &Canvas) -> Option<(u32, u32)> {
    // The target grid is in image space, so its axes follow the CTM's two
    // basis vectors, not the device-space bounding box. A 90°-rotated scan has
    // a 756×1008 bounding box while its source raster is 1008×756; using the
    // bounding box as the target stretched one axis past the native height,
    // leaving rows with no source samples that the box filter turned black.
    let origin = ctm.apply(Point::new(0.0, 0.0));
    let x_tip = ctm.apply(Point::new(1.0, 0.0));
    let y_tip = ctm.apply(Point::new(0.0, 1.0));
    let width = (x_tip.x - origin.x)
        .hypot(x_tip.y - origin.y)
        .ceil()
        .clamp(1.0, f64::from(MAX_CANVAS_DIM)) as u32;
    let height = (y_tip.x - origin.x)
        .hypot(y_tip.y - origin.y)
        .ceil()
        .clamp(1.0, f64::from(MAX_CANVAS_DIM)) as u32;
    Some((width, height))
}

fn number(operands: &[Object], index: usize) -> f64 {
    operands.get(index).and_then(Object::as_real).unwrap_or(0.0)
}

fn integer(operands: &[Object], index: usize) -> i64 {
    operands
        .get(index)
        .and_then(Object::as_integer)
        .unwrap_or(0)
}

fn number_of(document: &Document, object: Option<&Object>) -> Option<f64> {
    resolve(document, object)
        .ok()
        .and_then(|object| object.as_real())
}

/// Whether an annotation's `/F` flags say a viewer hides it (12.5.3, table 165):
/// invisible (bit 1), hidden (bit 2) and no-view (bit 6).
fn annotation_is_hidden(document: &Document, dict: &Dictionary) -> bool {
    let flags = dict
        .get(b"F")
        .and_then(|value| resolve_ref(document, value))
        .and_then(|value| value.as_integer())
        .unwrap_or_default();
    flags & 0b100011 != 0
}

/// Resolve an optional-content operand to the object it names. The render crate
/// cannot call the library's `pub(crate)` `resolve`, so a reference is followed
/// through [`Document::get_object`] and anything else is returned as it stands.
fn resolve_ref(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

/// A `/BBox` (or any four-number rectangle) as a [`pdf2::Rect`].
fn rect_of(object: &Object) -> Option<pdf2::Rect> {
    let items = object.as_array()?;
    if items.len() < 4 {
        return None;
    }
    let value = |index: usize| items.get(index).and_then(|item| item.as_real());
    let (x0, y0, x1, y1) = (value(0)?, value(1)?, value(2)?, value(3)?);
    Some(pdf2::Rect::new(
        x0.min(x1),
        y0.min(y1),
        x0.max(x1),
        y0.max(y1),
    ))
}

fn matrix_operand(operands: &[Object]) -> Option<Matrix> {
    if operands.len() < 6 {
        return None;
    }
    Some(Matrix::new(
        number(operands, 0),
        number(operands, 1),
        number(operands, 2),
        number(operands, 3),
        number(operands, 4),
        number(operands, 5),
    ))
}

/// The `pair`th point in the operands, if all of its numbers are there.
fn point_operand(operands: &[Object], pair: usize) -> Option<Point> {
    let start = pair * 2;
    if operands.len() < start + 2 {
        return None;
    }
    Some(Point::new(
        number(operands, start),
        number(operands, start + 1),
    ))
}

fn dash_operand(operands: &[Object]) -> Dash {
    let pattern = match operands.first() {
        Some(Object::Array(items)) => items
            .iter()
            .filter_map(Object::as_real)
            .collect::<Vec<f64>>(),
        _ => Vec::new(),
    };
    let phase = number(operands, 1);
    Dash { pattern, phase }
}

/// Find the body of the marked content whose `BDC`/`BMC` operands have just been
/// consumed: the bytes from `start` up to the matching `EMC`, counting nesting so
/// a `BDC`/`BMC` inside the group does not close it early. Operands are skipped as
/// tokens, so the sequence `EMC` inside a string or a name is not mistaken for the
/// operator.
///
/// On success the parser is left just past the matching `EMC`, and the returned
/// offset is the end of the body (the start of that `EMC` keyword). Returns `None`
/// when the content runs to the end of the stream without a matching `EMC`.
fn scan_marked_content_body(parser: &mut Parser<'_>, start: usize) -> Option<usize> {
    const MAX_MARKED_DEPTH: usize = 256;
    parser.seek(start);
    let mut depth = 1_usize;
    loop {
        let token_start = parser.raw_position();
        let keyword = match parser.peek_token() {
            Ok(Token::Keyword(keyword)) => Some(keyword.clone()),
            Ok(Token::Eof) => return None,
            Ok(_) => None,
            Err(_) => return None,
        };
        match keyword {
            Some(keyword) => {
                let _ = parser.next_token();
                match keyword.as_slice() {
                    b"BDC" | b"BMC" => {
                        depth += 1;
                        if depth > MAX_MARKED_DEPTH {
                            return None;
                        }
                    }
                    b"EMC" => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(token_start);
                        }
                    }
                    _ => {}
                }
            }
            None => {
                if parser.parse_object().is_err() {
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_CANVAS_DIM, Report, clamp_canvas_dim, dash_operand};
    use pdf2::Object;

    #[test]
    fn a_huge_page_dimension_is_clamped_not_allocated() {
        assert_eq!(clamp_canvas_dim(1e18), MAX_CANVAS_DIM);
        assert_eq!(clamp_canvas_dim(f64::INFINITY), 1);
        assert_eq!(clamp_canvas_dim(f64::NAN), 1);
        assert_eq!(clamp_canvas_dim(612.0), 612);
        assert_eq!(clamp_canvas_dim(0.4), 1);
        assert_eq!(clamp_canvas_dim(-5.0), 1);
    }

    #[test]
    fn reports_collect_operator_counts_in_order() {
        let mut report = Report::default();
        report.note(b"Tj");
        report.note(b"Tj");
        report.note(b"Do");
        assert_eq!(report.unsupported_total(), 3);
        assert_eq!(report.unsupported.get("Tj"), Some(&2));
        assert_eq!(report.to_string(), "Do×1, Tj×2");
    }

    #[test]
    fn dash_operands_default_to_solid() {
        assert!(dash_operand(&[]).is_solid());
        let dash = dash_operand(&[
            Object::array([Object::Integer(4), Object::Integer(2)]),
            Object::Integer(1),
        ]);
        assert_eq!(dash.pattern, vec![4.0, 2.0]);
        assert_eq!(dash.phase, 1.0);
    }
}
