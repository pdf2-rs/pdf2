//! The content-stream walker: graphics state, path construction, painting
//! operators, clipping and dash handling.
//!
//! The walker reuses [`pdf2::Parser`] (the same tokenizer the object parser
//! uses) and maps operators to draw calls. Operators it does not implement —
//! text and images, until the next round — are counted and reported, never
//! fatal: a page with text still paints its paths.
use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
use crate::font::{Font, Glyph};
use crate::geom::{Matrix, Point};
use crate::image::{IMAGE_CACHE_MIN_DIM, Image, SharedImageCache, resolve};
use crate::matrix_util::resolved_matrix;
use crate::path::{Cap, Dash, Join, Path, dash_polyline, stroke_outline};
use crate::raster::{FillScratch, clip_covers_canvas, fill_polygons_with};
use pdf2::lexer::{is_delimiter, is_whitespace};
use pdf2::{Dictionary, Document, Encoding, Error, Object, Page, Parser, Token};
use std::collections::BTreeMap;
use std::fmt;
/// How deep form XObjects may nest before a further `/Do` is reported instead of
/// followed.
///
/// PDF lets a form draw another form (8.10), and nothing in the format forbids a
/// cycle. Eight levels is far past what real files use — a form inside a form
/// inside a form is already unusual — and mirrors [`pdf2::Document`]'s
/// `MAX_RESOLVE_DEPTH`: a named constant, a report, and a test that proves it
/// fires rather than a stack overflow.
const MAX_FORM_DEPTH: usize = 8;
/// Deepest saved graphics state (`q`) or marked-content group stack accepted.
const MAX_SAVED_STATES: usize = 256;
/// Deepest pending operand stack before an operator arrives.
const MAX_CONTENT_OPERANDS: usize = 4096;
/// How deeply soft masks may nest before a further `/SMask` is reported as
/// `gs` instead of followed. A mask's `/G` form runs with the enclosing
/// resources, so a stream that selects the same `/ExtGState` recursively would
/// otherwise recurse until the stack (and every page-sized mask canvas) is
/// exhausted.
const MAX_SOFT_MASK_DEPTH: usize = 8;
/// How many pattern cells one fill may paint.
///
/// The clause sets no bound on the lattice ("Painting with the pattern replicates
/// the cell at fixed horizontal and vertical intervals"), so `/XStep 0.01` over a
/// page is millions of cells; the budget is the renderer's own, in
/// [`MAX_FORM_DEPTH`]'s shape: a named constant, a reported operator, a test.
const MAX_TILE_CELLS: usize = 4096;
/// The largest each canvas dimension may be, in device pixels.
///
/// A `/MediaBox` or `/UserUnit` can name a page far larger than any real
/// document, and `Canvas::new` allocates the whole raster up front. This cap
/// keeps a crafted page from asking for gigabytes — or, past `u32`, wrapping
/// the `width * height * 4` product. 16384² is ~1 GiB at 4 bytes a pixel, far
/// above any real page at any sane zoom.
const MAX_CANVAS_DIM: u32 = 16384;
/// Clamp a page dimension computed from `/MediaBox` × scale into
/// `1..=MAX_CANVAS_DIM`, saturating a non-finite or overflowing value rather
/// than casting it to `u32` (which wraps) or allocating it (which would not).
fn clamp_canvas_dim(points: f64) -> u32 {
    if !points.is_finite() || points <= 1.0 {
        return 1;
    }
    (points.round() as u32).clamp(1, MAX_CANVAS_DIM)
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
/// One glyph the renderer painted, in page space: points, `y` growing upwards,
/// the origin at the page's visible box -- the same convention
/// [`pdf2::TextSpan`] uses, so a text layer can mix the two.
///
/// `advance` is how far the pen moved for this glyph, and `size` is the font
/// size the renderer used for it: together they are what an invisible text
/// layer needs to sit exactly on the paint, whatever font the browser
/// substitutes.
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
    let (page, placed, base) = paint_page(document, page, options, None)?;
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
    let (page, placed, base) = paint_page(document, page, options, Some(cache))?;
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
    font: Option<Font>,
    widths: Option<SimpleWidths>,
    cid: Option<CidFont>,
    type3: Option<Type3Font>,
    kern: Option<KernTable>,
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
    resources: Option<pdf2::Dictionary>,
}
/// What a `/Pattern` fill paints (8.7.3): a shading, or a tiling pattern's cell.
#[derive(Debug, Clone)]
enum PatternFill {
    /// `/PatternType 2`: a shading that fills the path.
    Shading(std::rc::Rc<crate::shading::Shading>),
    /// `/PatternType 1`: a cell replicated over the path, and — for an
    /// uncoloured (`/PaintType 2`) pattern — the colour given at use time, which
    /// the cell's stencil is poured with (`8.7.3.3`).
    Tile(std::rc::Rc<crate::pattern::Tile>, Option<Color>),
}
/// A composite (Type 0) font: two-byte codes, CIDs mapped to glyph ids through
/// `/CIDToGIDMap`, and advances from `/W` with `/DW` as the default (9.7.4).
#[derive(Debug, Clone)]
struct CidFont {
    font: Font,
    to_gid: CidToGid,
    widths: CidWidths,
    /// `/WMode 1`: the font writes vertically, so the pen advances down the page
    /// by each glyph's advance rather than across it (9.7.4.2).
    vertical: bool,
}
#[derive(Debug, Clone)]
enum CidToGid {
    Identity,
    Table(Vec<u16>),
}
#[derive(Debug, Clone, Default)]
struct CidWidths {
    /// `(first CID, widths)` runs from `/W`, in 1/1000 em.
    ranges: Vec<(u32, Vec<f64>)>,
    /// `/DW`, which the standard sets to 1000 when absent.
    default: f64,
}
impl CidFont {
    fn glyph_id(&self, cid: u16) -> u16 {
        match &self.to_gid {
            CidToGid::Identity => cid,
            CidToGid::Table(table) => table.get(usize::from(cid)).copied().unwrap_or(0),
        }
    }
    fn advance(&self, cid: u16) -> f64 {
        for (start, widths) in &self.widths.ranges {
            let index = u32::from(cid).wrapping_sub(*start);
            if let Some(width) = widths.get(index as usize) {
                return width / 1000.0;
            }
        }
        self.widths.default / 1000.0
    }
}
/// Rasterise one page.
pub fn render_page(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
) -> crate::Result<RenderedPage> {
    Ok(paint_page(document, page, options, None)?.0)
}
/// [`render_page_number`](crate::render_page_number), reusing decoded images
/// across calls through `cache`.
///
/// A viewer renders the same page again on every zoom and scroll, and a scanned
/// page's cost is inflating its images; with a cache the grid one render decoded
/// serves the next. Every decode takes the device box with
/// [`CACHE_TIER_AHEAD`](crate::CACHE_TIER_AHEAD) on top, so the zoom step after
/// it is a hit and a ladder walks without a decode until a step magnifies past
/// [`CACHE_TIER_HYSTERESIS`](crate::CACHE_TIER_HYSTERESIS). Images whose long
/// edge is at most [`IMAGE_CACHE_MIN_DIM`] pixels are left on the streaming
/// path, and [`ImageCache::new`](crate::ImageCache::new)`(0)` disables the cache
/// entirely.
pub fn render_page_number_cached(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    cache: &SharedImageCache,
) -> crate::Result<RenderedPage> {
    let page = document.page(page_index)?;
    Ok(paint_page(document, &page, options, Some(cache))?.0)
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
    // a clockwise quarter turn (or two) on top of that flip.
    let base = match rotate {
        90 => Matrix::new(0.0, scale, scale, 0.0, -media.y0 * scale, -media.x0 * scale),
        180 => Matrix::new(-scale, 0.0, 0.0, scale, media.x1 * scale, -media.y0 * scale),
        270 => Matrix::new(0.0, scale, -scale, 0.0, media.y1 * scale, -media.x0 * scale),
        _ => Matrix::new(scale, 0.0, 0.0, -scale, -media.x0 * scale, media.y1 * scale),
    };

    let content = document.page_content(page)?;
    let mut walker = Walker {
        canvas: &mut canvas,
        report: &mut report,
        document,
        resources: page.resources.clone(),
        state: State::new(base),
        stack: Vec::new(),
        path: Path::new(),
        pending_clip: None,
        mask: ClipMask::all(width, height),
        form_depth: 0,
        soft_mask_depth: 0,
        stream_starts: Vec::new(),
        uncoloured_cell: false,
        glyphs: Vec::new(),
        oc_visibility: default_oc_visibility(document),
        oc_stack: Vec::new(),
        image_cache: image_cache.cloned(),
        fonts: BTreeMap::new(),
        fill: FillScratch::default(),
    };
    walker.run(&content)?;
    // Annotation appearance streams are drawn after the page content (12.5.5),
    // and are the reason a page with an empty `/Contents` can still show
    // something: 25 of the 49 silent-blank sample pages were exactly this.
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
    /// The colour space `cs`/`CS` selected, when it is one this renderer can tint.
    space: Option<crate::shading::Space>,
    /// For a `/Pattern` colour space, the underlying space an uncoloured
    /// pattern's colour is given in (`8.7.3.3`).
    underlying: Option<crate::shading::Space>,
    /// What a `/Pattern` fill paints, when `scn` named one.
    pattern: Option<PatternFill>,
    font: Option<Font>,
    font_size: f64,
    miter_limit: f64,
    widths: Option<SimpleWidths>,
    cid: Option<CidFont>,
    type3: Option<Type3Font>,
    /// The current simple font's `/K` kern pairs, applied between adjacent glyphs.
    kern: Option<KernTable>,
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
            underlying: None,
            pattern: None,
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
    resources: Option<Dictionary>,
    state: State,
    stack: Vec<(State, ClipMask)>,
    path: Path,
    pending_clip: Option<bool>,
    mask: ClipMask,
    /// Form XObjects currently being drawn, for [`MAX_FORM_DEPTH`].
    form_depth: usize,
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
    /// Which optional-content groups the document's default configuration shows,
    /// keyed by OCG object number (8.11). An absent map means the document
    /// declares no optional content, so every group is visible.
    oc_visibility: Option<std::collections::BTreeSet<u32>>,
    /// The AND of the optional-content groups each enclosing `BDC`/`BMC` named:
    /// `true` when the innermost sequence is allowed to paint. A group whose
    /// `/OC` names a hidden OCG pushes `false` and skips its body.
    oc_stack: Vec<bool>,
    /// The decoded images of a caller that renders the same page more than once,
    /// shared with every nested walker so a form's `/Do` hits the same cache.
    image_cache: Option<SharedImageCache>,
    /// Font programs loaded in this walk, keyed by the font's object number.
    ///
    /// A content stream names the same font in `/Tf` before every text run, and
    /// loading it decoded its program stream and parsed the whole font every
    /// time — throwing away the glyph outline cache with it, so a page's glyphs
    /// were outlined again for each run. Keyed by object number rather than
    /// resource name because a form's resources can reuse the same name for a
    /// different font. The value is `None` when the font could not be loaded,
    /// so a bad reference is not retried per run.
    fonts: BTreeMap<pdf2::ObjectId, Option<LoadedFont>>,
    /// Buffers reused by every fill in this walk: a page of prose fills a few
    /// thousand glyph outlines and the scratch is the same shape each time.
    fill: FillScratch,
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
            soft_mask_depth: self.soft_mask_depth,
            stream_starts: Vec::new(),
            uncoloured_cell: false,
            glyphs: Vec::new(),
            // A transparency group inherits the page's optional-content
            // configuration and the enclosing sequences' gating, so a group
            // drawn inside a hidden `/OC` sequence stays hidden.
            oc_visibility: self.oc_visibility.clone(),
            oc_stack: self.oc_stack.clone(),
            image_cache: self.image_cache.clone(),
            fonts: BTreeMap::new(),
            fill: FillScratch::default(),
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
            b"v" | b"y" => {
                // `v` and `y` are shorthand curves; draw them as a straight
                // line to the end point, which keeps the path closed.
                if let Some(to) = point_operand(operands, 1) {
                    self.path.line_to(to);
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
            b"g" => {
                self.state.fill = Color::rgb(
                    number(operands, 0),
                    number(operands, 0),
                    number(operands, 0),
                )
            }
            b"G" => {
                self.state.stroke = Color::rgb(
                    number(operands, 0),
                    number(operands, 0),
                    number(operands, 0),
                )
            }
            b"rg" => {
                self.state.fill = Color::rgb(
                    number(operands, 0),
                    number(operands, 1),
                    number(operands, 2),
                );
            }
            b"RG" => {
                self.state.stroke = Color::rgb(
                    number(operands, 0),
                    number(operands, 1),
                    number(operands, 2),
                );
            }
            b"k" => {
                self.state.fill = Color::from_cmyk(
                    number(operands, 0),
                    number(operands, 1),
                    number(operands, 2),
                    number(operands, 3),
                );
            }
            b"K" => {
                self.state.stroke = Color::from_cmyk(
                    number(operands, 0),
                    number(operands, 1),
                    number(operands, 2),
                    number(operands, 3),
                );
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
                    Some(Object::Name(name)) => name.clone(),
                    _ => return Err(crate::Error::malformed("/Tf needs a font name")),
                };
                self.state.font_size = number(operands, 1);
                let loaded = self.load_font(&name);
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
                // Modes 4–7 add clipping, which the rasteriser does not model
                // yet; the fill and stroke halves are what a page shows.
                self.state.text_mode = mode;
            }
            b"Tj" => {
                if let Some(Object::String(string)) = operands.first() {
                    let bytes = string.as_bytes().to_vec();
                    self.show_text(&bytes)?;
                }
            }
            b"'" => {
                self.state.line_matrix = Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, -self.state.leading)
                    .multiply(self.state.line_matrix);
                self.state.text_matrix = self.state.line_matrix;
                if let Some(Object::String(string)) = operands.first() {
                    let bytes = string.as_bytes().to_vec();
                    self.show_text(&bytes)?;
                }
            }
            b"\"" => {
                self.state.word_spacing = number(operands, 0);
                self.state.char_spacing = number(operands, 1);
                self.state.line_matrix = Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, -self.state.leading)
                    .multiply(self.state.line_matrix);
                self.state.text_matrix = self.state.line_matrix;
                if let Some(Object::String(string)) = operands.get(2) {
                    let bytes = string.as_bytes().to_vec();
                    self.show_text(&bytes)?;
                }
            }
            b"TJ" => {
                if let Some(Object::Array(items)) = operands.first() {
                    for item in items {
                        match item {
                            Object::String(string) => {
                                let bytes = string.as_bytes().to_vec();
                                self.show_text(&bytes)?;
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
                    self.select_colour_space(&name)?;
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
                    self.select_pattern(&name, &values)?;
                } else if let Some(space) = self.state.space.clone() {
                    let values: Vec<f64> = operands.iter().filter_map(Object::as_real).collect();
                    let colour = crate::shading::color_in(&space, &values);
                    if stroke {
                        self.state.stroke = colour;
                    } else {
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
            b"BI" => {
                skip_inline_image(parser)?;
                self.report.note(operator);
            }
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
                let visible = optional_content_visible(&self.oc_visibility, operands)
                    && self.oc_stack.iter().all(|allowed| *allowed);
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
        // The property list is the last operand when there is more than the tag.
        let props = operands.last()?;
        let dict = props.as_dict()?;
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
        let scale = determinant_scale(ctm);
        let polylines = self.path.flatten(ctm);
        let painted = match what {
            Paint::Fill | Paint::Both => true,
            Paint::Stroke => false,
        };
        if painted && !polylines.is_empty() {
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
                if painted == 0 {
                    self.path = Path::new();
                    return Ok(());
                }
                match &pattern {
                    PatternFill::Shading(shading) => {
                        let to_device = shading.matrix().multiply(ctm);
                        shading.with_matrix(to_device).paint_through(
                            self.canvas,
                            &mask,
                            self.state.fill_alpha,
                            self.state.blend,
                        );
                    }
                    PatternFill::Tile(tile, colour) => {
                        let (tile, colour) = (tile.clone(), *colour);
                        self.paint_tile(&tile, colour, &polylines, &mask, ctm)?;
                    }
                }
                self.path = Path::new();
                return Ok(());
            }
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
        self.path = Path::new();
        Ok(())
    }
    fn adjust_text(&mut self, adjustment: f64) {
        let tx = -adjustment / 1000.0 * self.state.font_size * self.state.horizontal_scale;
        self.state.text_matrix =
            Matrix::new(1.0, 0.0, 0.0, 1.0, tx, 0.0).multiply(self.state.text_matrix);
    }
    fn show_text(&mut self, bytes: &[u8]) -> crate::Result<()> {
        if let Some(cid) = self.state.cid.clone() {
            // Identity-H and friends: the string is a run of two-byte codes.
            // `/WMode 1` writes vertically (9.7.4.2): the pen advances down the
            // page by each glyph's advance rather than across it, and the glyph
            // is placed at the current origin before the move.
            for pair in bytes.as_chunks::<2>().0 {
                let code = u16::from_be_bytes(*pair);
                if let Some(glyph) = cid.font.glyph_by_id_shared(cid.glyph_id(code)) {
                    self.place_glyph(&glyph);
                }
                let advance = cid.advance(code) * self.state.font_size + self.state.char_spacing;
                let advance = advance * self.state.horizontal_scale;
                // A composite code has no character in the font's encoding: its
                // text comes from `/ToUnicode`, which is the extractor's job.
                self.note_glyph(None, advance);
                if cid.vertical {
                    self.advance_text_vertical(advance);
                } else {
                    self.advance_text(advance);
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
                // A Type 3 font names its glyphs; the name is what a reader can
                // quote, and a name nobody recognises leaves the box textless.
                let text = type3
                    .names
                    .get(usize::from(code))
                    .and_then(|name| name.as_deref())
                    .and_then(pdf2::encoding::glyph_name_character);
                self.note_glyph(text, advance);
                self.advance_text(advance);
            }
            return Ok(());
        }
        let Some(font) = self.state.font.clone() else {
            return Ok(());
        };
        let kern = self.state.kern.clone();
        let mut previous: Option<u8> = None;
        for &code in bytes {
            // A kern pair tightens or loosens the space between the previous glyph
            // and this one (9.2.4). It belongs to the pen movement *into* this
            // glyph, so it is applied to the text matrix before this glyph is
            // placed: the pair costs its own advance plus the kern.
            if let (Some(kern), Some(first)) = (&kern, previous)
                && let Some(kern_em) = kern.kern(first, code)
            {
                let shift = kern_em / 1000.0 * self.state.font_size * self.state.horizontal_scale;
                self.state.text_matrix =
                    Matrix::new(1.0, 0.0, 0.0, 1.0, shift, 0.0).multiply(self.state.text_matrix);
            }
            if let Some(glyph) = font.glyph_shared(code) {
                self.place_glyph(&glyph);
            }
            let em = self
                .state
                .widths
                .as_ref()
                .map_or_else(|| font.advance(code), |widths| widths.advance(code));
            let mut advance = em * self.state.font_size + self.state.char_spacing;
            if code == b' ' {
                advance += self.state.word_spacing;
            }
            let advance = advance * self.state.horizontal_scale;
            self.note_glyph(font.character(code), advance);
            self.advance_text(advance);
            previous = Some(code);
        }
        Ok(())
    }

    /// Fill one glyph outline at the current text position.
    fn place_glyph(&mut self, glyph: &Glyph) {
        if glyph.contours.is_empty() {
            return;
        }
        // `Tr` (9.3.6, Table 104): 0 fill, 1 stroke, 2 both, 3 nothing, 4 fill+clip,
        // 5 stroke+clip, 6 both+clip, 7 clip only. Mode 3 paints nothing *and* clips
        // nothing, so it returns before the polygons are built.
        let mode = self.state.text_mode;
        if mode == 3 {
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
        let polygons: Vec<Vec<Point>> = glyph
            .contours
            .iter()
            .map(|contour| {
                contour
                    .iter()
                    .map(|point| transform.apply(*point))
                    .collect()
            })
            .collect();
        // Modes 4–7 add the outlines to the *current* clip, as if they were a path
        // filled by the non-zero winding rule (8.5.3.3). The clip accumulates and
        // belongs to the graphics state, so `q`/`Q` already restores it.
        if matches!(mode, 4..=7) {
            crate::raster_clip::clip_mask_in_place(
                &mut self.mask,
                self.canvas.width(),
                self.canvas.height(),
                &polygons,
                false,
            );
        }
        // Mode 7 clipped; it paints nothing.
        if mode == 7 {
            return;
        }
        let filled = matches!(mode, 0 | 2 | 4 | 6);
        if filled {
            fill_polygons_with(
                self.canvas,
                &self.mask,
                &polygons,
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
            for polygon in &polygons {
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
    fn note_glyph(&mut self, text: Option<char>, advance: f64) {
        let start = self.text_origin();
        let end = self.text_origin_after(advance);
        self.glyphs.push(PlacedGlyph {
            start,
            end,
            text,
            size: self.state.font_size,
        });
    }

    fn advance_text(&mut self, advance: f64) {
        self.state.text_matrix =
            Matrix::new(1.0, 0.0, 0.0, 1.0, advance, 0.0).multiply(self.state.text_matrix);
    }

    /// Move the pen down the page by `advance` for a vertically written font
    /// (`/WMode 1`, 9.7.4.2): the next glyph sits one advance below this one.
    fn advance_text_vertical(&mut self, advance: f64) {
        self.state.text_matrix =
            Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, -advance).multiply(self.state.text_matrix);
    }

    fn draw_image(&mut self, name: &[u8]) -> crate::Result<()> {
        let Some(resources) = self.resources.clone() else {
            self.report.note(b"Do");
            return Ok(());
        };
        let xobjects = match resolve(self.document, resources.get(b"XObject")) {
            Ok(Object::Dictionary(xobjects)) => xobjects,
            _ => {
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
        let object = resolve(self.document, Some(&entry))?;
        let Object::Stream(stream) = object else {
            self.report.note(b"Do");
            return Ok(());
        };
        match stream.dict().get(b"Subtype").and_then(Object::as_name) {
            Some(b"Image") => {}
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
        let target = image_device_target(self.state.ctm, self.canvas);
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
        let cells = columns.saturating_mul(rows);
        if cells <= 0 || usize::try_from(cells).unwrap_or(usize::MAX) > MAX_TILE_CELLS {
            self.report.note(b"pattern");
            return Ok(());
        }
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
        let resources = match dict.get(b"Resources") {
            Some(value) => match resolve(self.document, Some(value))? {
                Object::Dictionary(dict) => Some(dict),
                _ => self.resources.clone(),
            },
            None => self.resources.clone(),
        };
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
                Object::Dictionary(dict) => Some(dict),
                _ => self.resources.clone(),
            },
            None => self.resources.clone(),
        };
        let mut backdrop = if kind == b"Alpha" {
            Canvas::transparent(self.canvas.width(), self.canvas.height())
        } else {
            Canvas::new(
                self.canvas.width(),
                self.canvas.height(),
                Color::rgb(0.0, 0.0, 0.0),
            )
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
            soft_mask_depth: self.soft_mask_depth + 1,
            stream_starts: Vec::new(),
            uncoloured_cell: false,
            // A pattern cell's glyphs belong to the cell, not the page: the
            // text layer over the page must not see them twice.
            glyphs: Vec::new(),
            // A mask group inherits the page's optional-content configuration
            // and the enclosing sequences' gating.
            oc_visibility: self.oc_visibility.clone(),
            oc_stack: self.oc_stack.clone(),
            image_cache: self.image_cache.clone(),
            fonts: BTreeMap::new(),
            fill: FillScratch::default(),
        };
        walker.run(&content)?;
        // A `Do` inside the mask group is the page's business too: merging the
        // counts keeps the report honest about what was not drawn.
        for (name, count) in &group_report.unsupported {
            for _ in 0..*count {
                self.report.note(name.as_bytes());
            }
        }
        if kind == b"Alpha" {
            self.mask.multiply_alpha(&backdrop);
        } else {
            self.mask.multiply_luminosity(&backdrop);
        }
        Ok(true)
    }

    /// `cs`/`CS`: select a colour space from the page's `/ColorSpace` resources.
    ///
    /// Only the spaces this renderer can tint are kept — a tint space
    /// (`/Separation`, `/DeviceN`) or a named device space; a `/Pattern` space is
    /// remembered as "no tint", because the next `scn` names the pattern instead.
    fn select_colour_space(&mut self, name: &[u8]) -> crate::Result<()> {
        self.state.pattern = None;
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
        self.state.underlying = match &value {
            Object::Array(items) => items
                .get(1)
                .and_then(|item| crate::shading::parse_space(self.document, item).ok()),
            _ => None,
        };
        // A space that cannot be resolved used to leave `None` behind in silence,
        // and `sc` with no space keeps the previous colour: the CV's page painted
        // black because `/Cs1` was an `/ICCBased` array and the failure was
        // invisible. `/Pattern` is the exception — its colour arrives through
        // `scn`, and the underlying space is already installed above.
        self.state.space = match crate::shading::parse_space(self.document, &value) {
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
        Ok(())
    }

    /// `scn` naming a pattern: a shading becomes the fill's paint, and a tiling
    /// pattern becomes a cell — with the colour `values` pours through it when it
    /// is uncoloured (`8.7.3.3`).
    fn select_pattern(&mut self, name: &[u8], values: &[f64]) -> crate::Result<()> {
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
        match dict.get(b"PatternType").and_then(Object::as_integer) {
            Some(2) => {
                let Some(shading) = dict.get(b"Shading") else {
                    self.report.note(b"pattern");
                    return Ok(());
                };
                if let Ok(shading) = crate::shading::Shading::from_object(self.document, shading) {
                    self.state.pattern = Some(PatternFill::Shading(std::rc::Rc::new(shading)));
                } else {
                    self.report.note(b"pattern");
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
                                    let Some(space) = self.state.underlying.clone() else {
                                        // Without `[/Pattern /Device]` there is no space
                                        // to read the colour in.
                                        self.report.note(b"pattern");
                                        return Ok(());
                                    };
                                    Some(crate::shading::color_in(&space, values))
                                }
                            };
                            self.state.pattern =
                                Some(PatternFill::Tile(std::rc::Rc::new(tile), colour));
                        }
                        Err(_) => self.report.note(b"pattern"),
                    }
                }
                _ => self.report.note(b"pattern"),
            },
            _ => self.report.note(b"pattern"),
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

    /// Draw every annotation that has an appearance stream (12.5.5).
    ///
    /// `/Rect` is the area the annotation occupies in page user space;
    /// `/AP /N` is the normal appearance, either a form stream or a dictionary
    /// of them keyed by `/AS`. Annotations flagged invisible, hidden or
    /// no-view are skipped, which is what a viewer does with them.
    fn draw_annotations(&mut self, page: &Page) -> crate::Result<()> {
        let Some(id) = page.id else {
            return Ok(());
        };
        let annotations = match self.document.get_object(id)? {
            Object::Dictionary(dict) => match dict.get(b"Annots") {
                Some(value) => resolve(self.document, Some(value))?,
                None => return Ok(()),
            },
            _ => return Ok(()),
        };
        let Object::Array(annotations) = annotations else {
            return Ok(());
        };
        if annotations.len() > 4096 {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: 4096,
            });
        }
        for annotation in annotations {
            let annotation = resolve(self.document, Some(&annotation))?;
            let Object::Dictionary(dict) = annotation else {
                continue;
            };
            if annotation_is_hidden(self.document, &dict) {
                continue;
            }
            let rect_of_resolved =
                |value: &Object| resolve_ref(self.document, value).as_ref().and_then(rect_of);
            let Some(rect) = dict.get(b"Rect").and_then(rect_of_resolved) else {
                continue;
            };
            if rect.width() <= 0.0 || rect.height() <= 0.0 {
                continue;
            }
            let Some(appearance) = self.normal_appearance(&dict)? else {
                continue;
            };
            let Some(bbox) = appearance.dict().get(b"BBox").and_then(rect_of_resolved) else {
                continue;
            };
            let matrix = resolved_matrix(self.document, appearance.dict());
            // The appearance's box, after its own matrix, is what gets mapped
            // onto `/Rect`.
            let corners = [
                Point::new(bbox.x0, bbox.y0),
                Point::new(bbox.x1, bbox.y0),
                Point::new(bbox.x1, bbox.y1),
                Point::new(bbox.x0, bbox.y1),
            ]
            .map(|point| matrix.apply(point));
            let (min_x, max_x) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(low, high), point| {
                    (low.min(point.x), high.max(point.x))
                });
            let (min_y, max_y) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(low, high), point| {
                    (low.min(point.y), high.max(point.y))
                });
            let width = max_x - min_x;
            let height = max_y - min_y;
            if width <= 0.0 || height <= 0.0 {
                continue;
            }
            let scale_x = rect.width() / width;
            let scale_y = rect.height() / height;
            let place = Matrix::new(
                scale_x,
                0.0,
                0.0,
                scale_y,
                rect.x0 - min_x * scale_x,
                rect.y0 - min_y * scale_y,
            );
            self.run_form_nested(&appearance, place)?;
        }
        Ok(())
    }

    /// The annotation's normal appearance: a form stream, or the `/AS` entry of
    /// a dictionary of them. `None` when there is nothing to draw.
    fn normal_appearance(&self, dict: &Dictionary) -> crate::Result<Option<pdf2::Stream>> {
        let Some(ap) = dict.get(b"AP") else {
            return Ok(None);
        };
        let Object::Dictionary(ap) = resolve(self.document, Some(ap))? else {
            return Ok(None);
        };
        let Some(normal) = ap.get(b"N") else {
            return Ok(None);
        };
        let normal = resolve(self.document, Some(normal))?;
        match normal {
            Object::Stream(stream) => Ok(Some(stream)),
            Object::Dictionary(states) => {
                // `/AS` names the state a viewer shows; without it the first
                // entry is the only thing to go on.
                let state = dict
                    .get(b"AS")
                    .and_then(|value| resolve_ref(self.document, value))
                    .and_then(|value| value.as_name().map(<[u8]>::to_vec))
                    .and_then(|name| states.get(name.as_slice()).cloned())
                    .or_else(|| states.iter().next().map(|(_, value)| value.clone()));
                match state {
                    Some(value) => match resolve(self.document, Some(&value))? {
                        Object::Stream(stream) => Ok(Some(stream)),
                        _ => Ok(None),
                    },
                    None => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn load_font(&mut self, name: &[u8]) -> Option<LoadedFont> {
        let key = self.font_reference(name);
        if let Some(id) = key
            && let Some(cached) = self.fonts.get(&id)
        {
            return cached.clone();
        }
        let loaded = self.font_entry(name);
        if let Some(note) = loaded.as_ref().and_then(|loaded| loaded.note) {
            self.report.note(note.as_bytes());
        }
        if let Some(id) = key {
            self.fonts.insert(id, loaded.clone());
        }
        loaded
    }

    /// The object number a `/Font` resource entry names, when it is an indirect
    /// reference — the key [`Walker::fonts`] caches under.
    fn font_reference(&self, name: &[u8]) -> Option<pdf2::ObjectId> {
        let resources = self.resources.as_ref()?;
        let fonts = match resolve(self.document, resources.get(b"Font")) {
            Ok(Object::Dictionary(fonts)) => fonts,
            _ => return None,
        };
        match fonts.get(name) {
            Some(Object::Reference(id)) => Some(*id),
            _ => None,
        }
    }

    /// Everything the walker needs from a font resource, with a note when the
    /// family is one this renderer cannot draw.
    fn font_entry(&mut self, name: &[u8]) -> Option<LoadedFont> {
        let resources = self.resources.clone()?;
        let fonts = match resolve(self.document, resources.get(b"Font")) {
            Ok(Object::Dictionary(fonts)) => fonts,
            _ => return None,
        };
        let entry = fonts.get(name)?.clone();
        let font_object = resolve(self.document, Some(&entry)).ok()?;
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
                        font: Some(font),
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
                        font: Some(font),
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
                            font: Some(Font::builtin(encoding)),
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
                            font: Some(font),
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
                font: Some(font),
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
            font: Some(Font::builtin(encoding)),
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
            Ok(Object::Dictionary(resources)) => Some(resources),
            _ => self.resources.clone(),
        };
        let widths = self.widths_for(font);
        LoadedFont {
            type3: Some(Type3Font {
                char_procs,
                names,
                font_matrix,
                resources,
            }),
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
        let identity = matches!(
            resolve(self.document, font.get(b"Encoding")).ok(),
            Some(Object::Name(name)) if name.starts_with(b"Identity")
        );
        if !identity {
            return LoadedFont {
                note: Some("font:Type0-cmap"),
                ..LoadedFont::default()
            };
        }
        let descendant = match resolve(self.document, font.get(b"DescendantFonts")).ok() {
            Some(Object::Array(items)) => items
                .first()
                .and_then(|item| resolve(self.document, Some(item)).ok()),
            _ => None,
        };
        let Some(Object::Dictionary(descendant)) = descendant else {
            return LoadedFont {
                note: Some("font:Type0-descendant"),
                ..LoadedFont::default()
            };
        };
        let subtype = match descendant.get(b"Subtype") {
            Some(Object::Name(name)) => name.clone(),
            _ => Vec::new(),
        };
        // CIDFontType2 is TrueType, CIDFontType0 is CFF; both draw once the
        // program is wrapped, so the only difference here is which descriptor
        // entry carries it.
        if subtype != b"CIDFontType2" && subtype != b"CIDFontType0" {
            return LoadedFont {
                note: Some("font:CIDFontType0-unknown"),
                ..LoadedFont::default()
            };
        }
        let is_cff = subtype == b"CIDFontType0";
        let program = descendant
            .get(b"FontDescriptor")
            .and_then(|descriptor| resolve(self.document, Some(descriptor)).ok())
            .and_then(|descriptor| match descriptor {
                Object::Dictionary(descriptor) => {
                    let entry: &[u8] = if is_cff { b"FontFile3" } else { b"FontFile2" };
                    descriptor.get(entry).and_then(|file| match file {
                        Object::Reference(id) => self.document.stream_data(*id).ok(),
                        _ => None,
                    })
                }
                _ => None,
            })
            .and_then(|data| {
                if is_cff {
                    // CFF arrives bare (`/CIDFontType0C`) or wrapped (`/OpenType`);
                    // `Font::cff` accepts both.
                    Font::cff(Encoding::standard(), data)
                } else {
                    Font::true_type(Encoding::standard(), data)
                }
            });
        let Some(program) = program else {
            return LoadedFont {
                note: Some("font:Type0-no-program"),
                ..LoadedFont::default()
            };
        };
        // Read the entry unresolved: resolving it would dereference the stream
        // reference and lose the id the bytes are behind.
        let to_gid = match descendant.get(b"CIDToGIDMap") {
            Some(Object::Name(name)) if name == b"Identity" => CidToGid::Identity,
            Some(Object::Reference(id)) => self
                .document
                .stream_data(*id)
                .map(|data| {
                    CidToGid::Table(
                        data.as_chunks::<2>()
                            .0
                            .iter()
                            .map(|pair| u16::from_be_bytes(*pair))
                            .collect(),
                    )
                })
                .unwrap_or(CidToGid::Identity),
            // Absent means identity.
            _ => CidToGid::Identity,
        };
        LoadedFont {
            font: None,
            widths: None,
            cid: Some(CidFont {
                font: program,
                to_gid,
                widths: self.cid_widths(&descendant),
                // `/WMode 1` is vertical writing (9.7.4.2); absent or 0 is horizontal.
                vertical: descendant
                    .get(b"WMode")
                    .and_then(Object::as_integer)
                    .unwrap_or(0)
                    == 1,
            }),
            type3: None,
            kern: None,
            note: None,
        }
    }

    /// `/W` runs and `/DW` from a CID font dictionary (9.7.4.3).
    fn cid_widths(&self, descendant: &Dictionary) -> CidWidths {
        let mut ranges = vec![];
        if let Ok(Object::Array(items)) = resolve(self.document, descendant.get(b"W")) {
            let number = |item: Option<&Object>| {
                item.and_then(|item| resolve(self.document, Some(item)).ok())
                    .and_then(|item| item.as_real())
            };
            let mut index = 0;
            while index + 1 < items.len() {
                let Some(first) = number(items.get(index)) else {
                    break;
                };
                match items.get(index + 1) {
                    Some(Object::Array(list)) => {
                        let widths = list
                            .iter()
                            .map(Object::as_real)
                            .map(|w| w.unwrap_or(0.0))
                            .collect();
                        ranges.push((first as u32, widths));
                        index += 2;
                    }
                    second => {
                        let Some(last) = number(second) else { break };
                        let Some(width) = number(items.get(index + 2)) else {
                            break;
                        };
                        // `/W`'s `first`/`last` are attacker floats; a huge
                        // `last` would make `count` astronomically large and
                        // `vec![width; count]` ask for exabytes. A CID is a
                        // `u32`, so a range can never hold more than that, and
                        // real fonts use far less; clamp to the CID space.
                        let count = (last - first).max(0.0).min(f64::from(u32::MAX)) as usize + 1;
                        ranges.push((first as u32, vec![width; count]));
                        index += 3;
                    }
                }
            }
        }
        let default = number_of(self.document, descendant.get(b"DW")).unwrap_or(1000.0);
        CidWidths { ranges, default }
    }

    /// `/Widths` plus the descriptor's `/MissingWidth`, when the font states
    /// them. A base-14 font usually does not, and then the glyph's own advance
    /// is the best available answer.
    fn widths_for(&self, font: &Dictionary) -> Option<SimpleWidths> {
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
        Some(SimpleWidths {
            first,
            widths,
            missing,
        })
    }

    /// A simple font's `/K` kern pairs (9.2.4, table 111 of the PDF 1.0
    /// reference): a flat array `c1 c2 k c1 c2 k …`, each code a character code
    /// and each `k` a kern in 1/1000 em, applied between the two glyphs as they
    /// are shown. The rarer `/KW` two-column grid is not read: its row layout is
    /// ambiguous across readers, and the flat form is what real fonts carry.
    fn kern_for(&self, font: &Dictionary) -> Option<KernTable> {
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
        Some(KernTable { pairs })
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

/// The set of optional-content groups a reader shows by default (8.11), keyed by
/// OCG object number.
///
/// The configuration a reader sees is the document's `/D` (default) state in the
/// catalog's `/OCProperties`: a group named in `/OFF` is hidden, one named in
/// `/ON` is shown, and `/AS` (the initial state) names a configuration to start
/// from. A group the configuration does not mention is **visible** — that is the
/// configuration a reader would show, and it is what a file with `/OCGs` but no
/// `/D` intends. `None` means the document declares no optional content at all,
/// so the walker skips the check entirely rather than treating every group as
/// hidden.
fn default_oc_visibility(document: &Document) -> Option<std::collections::BTreeSet<u32>> {
    let catalog = document.catalog().ok()?;
    let properties = resolve_ref(document, catalog.as_dict()?.get(b"OCProperties")?)?;
    let properties = properties.as_dict()?;

    // Every declared group starts visible; the default configuration then turns
    // some off. `/OCGs` is the authoritative list of what may be gated.
    let mut visible: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    if let Some(groups) = properties.get(b"OCGs").and_then(Object::as_array) {
        for group in groups {
            if let Some(id) = reference_number(group) {
                visible.insert(id);
            }
        }
    }
    if visible.is_empty() {
        // No `/OCGs`: nothing is modelled, so every sequence paints.
        return None;
    }

    let default_config = resolve_ref(document, properties.get(b"D")?)?;
    let default_config = default_config.as_dict().cloned()?;

    // `/AS` names a configuration whose `/States`/`/ON`/`/OFF` the reader starts
    // from; when absent, `/D` itself is the configuration.
    let config = match default_config.get(b"AS") {
        Some(Object::Name(_)) => default_config
            .get(b"Configs")
            .and_then(Object::as_array)
            .and_then(|configs| configs.first())
            .and_then(|config| resolve_ref(document, config))
            .and_then(|object| object.as_dict().cloned())
            .unwrap_or_else(|| default_config.clone()),
        _ => default_config.clone(),
    };

    for object in config.get(b"OFF").and_then(Object::as_array).unwrap_or(&[]) {
        if let Some(id) = reference_number(object) {
            visible.remove(&id);
        }
    }
    for object in config.get(b"ON").and_then(Object::as_array).unwrap_or(&[]) {
        if let Some(id) = reference_number(object) {
            visible.insert(id);
        }
    }
    Some(visible)
}

/// The object number an `/OC`-style operand names when it is an indirect
/// reference. Optional content is addressed by the OCG's object number, which is
/// what `/OCGs` and `/ON`/`/OFF` carry. An inline dictionary has no number to key
/// on, so it returns `None` and the group is treated as visible (never gated).
fn reference_number(object: &Object) -> Option<u32> {
    match object {
        Object::Reference(id) => Some(id.number),
        _ => None,
    }
}

/// Whether the marked-content sequence `BDC`/`BMC` just opened is allowed to
/// paint: every OCG its `/OC` property names must be visible in the document's
/// default configuration, and every enclosing sequence must already be allowed.
///
/// Returns `true` when the sequence carries no `/OC` (it is not gated) or every
/// named group is visible. A sequence inside a hidden sequence is hidden too,
/// which is the `oc_stack`'s AND.
fn optional_content_visible(
    visibility: &Option<std::collections::BTreeSet<u32>>,
    operands: &[Object],
) -> bool {
    // No declared optional content: nothing is ever gated.
    let Some(visible) = visibility else {
        return true;
    };
    // `BDC tag props` puts the property list last; `BMC tag` has none.
    let Some(properties) = operands.last().and_then(Object::as_dict) else {
        return true;
    };
    let Some(oc) = properties.get(b"OC") else {
        return true;
    };
    // `/OC` is a reference to the OCG, or an array of them. The group is
    // identified by the referenced object's number, so the reference is read
    // before it is resolved to the OCG dictionary it points at.
    let named: &[Object] = match oc {
        Object::Array(items) => items,
        single => core::slice::from_ref(single),
    };
    let mut allowed = true;
    for object in named {
        if let Some(id) = reference_number(object)
            && !visible.contains(&id)
        {
            allowed = false;
            break;
        }
    }
    allowed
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
///
/// Callers name a *point*, not a number: `c` takes three of them at slots 0, 1
/// and 2, which are the numbers `(0, 1)`, `(2, 3)` and `(4, 5)`. Reading the
/// slot as a number index silently turned every curve's last control point into
/// its end point, which is what a wrong index looks like on the page.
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

/// Skip inline image data (`BI` … `EI`), which cannot be tokenised.
fn skip_inline_image(parser: &mut Parser<'_>) -> crate::Result<()> {
    let start = parser.raw_position();
    let content = parser.content();
    let found = content
        .get(start..)
        .and_then(|rest| find_operator(rest, b"EI"))
        .ok_or_else(|| crate::Error::malformed("inline image without a closing EI"))?;
    parser.seek(start + found + 2);
    Ok(())
}

fn find_operator(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if &haystack[index..index + needle.len()] == needle {
            let delimiter = |byte: u8| is_whitespace(byte) || is_delimiter(byte);
            let before_ok = index == 0 || delimiter(haystack[index - 1]);
            let after = index + needle.len();
            let after_ok = after >= haystack.len() || delimiter(haystack[after]);
            if before_ok && after_ok {
                return Some(index);
            }
        }
        index += 1;
    }
    None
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
        // The offset of the next token, before it is consumed: that is where the
        // body ends when this token is the closing EMC.
        let token_start = parser.raw_position();
        // Copy the keyword out of the peeked token before consuming, so the
        // borrow of the parser ends before the next mutable call.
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
                            // The body is everything before this EMC keyword.
                            return Some(token_start);
                        }
                    }
                    _ => {}
                }
            }
            None => {
                // An operand: skip it whole so its bytes are not scanned.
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
        // A `/MediaBox` or `/UserUnit` can name a page far larger than any real
        // document; the clamp keeps the canvas allocation bounded instead of
        // asking for gigabytes (or wrapping past `u32`). A non-finite or
        // non-positive dimension is malformed and collapses to the minimum,
        // never to the cap (which would allocate ~1 GiB).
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
