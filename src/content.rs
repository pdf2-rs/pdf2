//! Content-stream interpretation, far enough to extract text (§7.8.2, §9).
//!
//! The interpreter walks a decoded content stream with the same tokenizer the
//! object parser uses: operands are pushed on a stack and the operator that
//! follows consumes them. Only the text operators change what is extracted —
//! `BT`, `ET`, `Tf`, `Td`, `TD`, `T*`, `TL`, `Tm`, `Tc`, `Tw`, `Tz`, `Ts`,
//! `Tj`, `TJ`, `'` and `"` — while everything else is consumed and ignored, so
//! graphics-heavy pages do not disturb the text run.
//!
//! Limits, on purpose and documented in the README: simple fonts (Type1,
//! TrueType, Type3 with a single-byte encoding) and composite (Type0) fonts that
//! carry a `/ToUnicode` CMap over an Identity encoding. Composite fonts split
//! codes by the CMap's code space and advance the pen by `/W`/`/DW`; a simple
//! font with `/Widths` or `/MissingWidth` does the same. Without widths, gaps
//! are not guessed and spaces come from the text or wide `TJ` adjustments.
//!
//! Lines are ordered geometrically — descending `y`, then ascending `x` — rather
//! than by the order the content stream paints them, because a writer is free to
//! paint a page bottom-up or in stripes; `ShowText-ShadingPattern.pdf` in the
//! corpus paints 2, 1, 4, 3 and reads 1, 2, 3, 4. The decision and its limits are
//! in `docs/adr/0002-text-extraction-shape.md`.
use crate::document::Document;
use crate::encoding::Encoding;
use crate::error::{Error, Result};
use crate::lexer::Token;
use crate::lexer::reference::ContentItem;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Page;
use crate::page::Rect;
use crate::parser::Parser;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

#[path = "content_cmap.rs"]
mod content_cmap;
#[path = "content_font.rs"]
mod content_font;
use content_cmap::{CodeMap, VerticalMetrics};
#[path = "content_state.rs"]
mod state;
/// A `TJ` adjustment larger than this (in thousandths of an em) is treated as
/// a word gap. Wire values land between 200 and 400 for a real space.
const WORD_GAP: f64 = 200.0;
/// Deepest `q` or marked-content nesting text extraction accepts.
const MAX_STATE_DEPTH: usize = 256;
/// Deepest pending operand stack before an operator arrives.
const MAX_OPERANDS: usize = 4096;
/// Most distinct lines one page's content may create. Each new line scans the
/// existing lines to find its position, so an unbounded count turns a small
/// content stream into quadratic work and unbounded line allocations.
const MAX_LINES: usize = 4096;
/// Movement in text space smaller than this is the same line.
const LINE_TOLERANCE: f64 = 0.01;
/// A run of text at one position, before the lines are put in reading order.
#[derive(Debug, Default)]
struct Line {
    /// Text-space position of the line's first character.
    x: f64,
    y: f64,
    text: String,
    /// The text matrix composed with the CTM when the line was started, so the
    /// reader gets page space and the writer's transforms alike (`ADR 0008`).
    matrix: Matrix,
    /// Font size in effect, which is the box's height in text space.
    size: f64,
    /// `Ts` and `Tz` in effect, which shift the baseline and scale horizontal advances.
    rise: f64,
    horizontal_scale: f64,
    /// Whether the line runs vertically (`/WMode 1`).
    vertical: bool,
    /// How far the pen advanced on this line, in text space.
    advance: f64,
    leading: f64,
    /// Each character's advance in text space, which lets a run be sliced by
    /// offset. Empty when the font states none (the estimate then applies).
    advances: Vec<f64>,
}
/// A 2-D affine transform, the six numbers `cm` and `Tm` take.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Matrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}
impl Matrix {
    const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };
    /// `self × other`: `other` is applied first, as PDF's matrix product is.
    fn multiply(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.b * other.c,
            b: self.a * other.b + self.b * other.d,
            c: self.c * other.a + self.d * other.c,
            d: self.c * other.b + self.d * other.d,
            e: self.e * other.a + self.f * other.c + other.e,
            f: self.e * other.b + self.f * other.d + other.f,
        }
    }
    fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}
/// A CID's advance width, from `/W` with `/DW` as the default (9.7.4.3).
#[derive(Debug, Clone, Default)]
struct Widths {
    /// `/DW`, in thousandths of an em.
    default: f64,
    /// `/W` entries: first CID, last CID, widths in order.
    runs: Vec<(u32, u32, Vec<f64>)>,
}
impl Widths {
    /// The advance for `cid`, in thousandths of an em.
    ///
    /// `/W` runs are sorted by their first CID when parsed, so the lookup is a
    /// binary search instead of a linear scan over every declared range — a
    /// large CJK font can declare thousands of runs and a page hits one per
    /// glyph.
    fn width(&self, cid: u32) -> f64 {
        let index = self.runs.partition_point(|(first, _, _)| *first <= cid);
        let Some((first, last, widths)) = index.checked_sub(1).map(|pos| &self.runs[pos]) else {
            return self.default;
        };
        if cid > *last {
            return self.default;
        }
        // A range form (`c_first c_last w`) stores one width for every CID in
        // the span; an array form lists one width per CID.
        if widths.len() == 1 {
            return widths[0];
        }
        let offset = usize::try_from(cid - first).unwrap_or(usize::MAX);
        widths.get(offset).copied().unwrap_or(self.default)
    }
}
/// A font, and the way its codes turn into text.
#[derive(Debug, Clone)]
enum Font {
    /// One byte per code, resolved through an encoding table.
    Simple {
        /// Code → character table.
        encoding: Encoding,
        /// `/Widths` and the descriptor's `/MissingWidth`, when they state a real
        /// advance; without them the box falls back to the documented estimate.
        widths: Option<SimpleWidths>,
    },
    /// A composite font: codes split by the CMap's code space, text from
    /// `/ToUnicode` or a predefined CMap, advances from `/W` and `/DW`.
    Composite {
        /// Code → text, from `/ToUnicode` when present, otherwise from the
        /// predefined CMap the `/Encoding` names.
        map: CodeMap,
        /// CID advances.
        widths: Widths,
        /// `/W2`/`/DW2` vertical metrics when the CMap writes vertically.
        vertical: Option<VerticalMetrics>,
    },
}
impl Font {
    /// Whether `decode` reports advances, so the pen can be tracked.
    fn tracks_advances(&self) -> bool {
        !matches!(self, Self::Simple { widths: None, .. })
    }
    /// Whether the font writes vertically (`/WMode 1`).
    fn is_vertical(&self) -> bool {
        matches!(
            self,
            Self::Composite {
                vertical: Some(_),
                ..
            }
        )
    }
}
/// Most parsed fonts one document keeps cached across pages and extractions.
const MAX_CACHED_FONTS: usize = 16;
/// Parsed fonts reused across pages and repeated extractions of one document.
pub(crate) struct FontCache {
    entries: Vec<(ObjectId, Arc<Font>)>,
}
impl core::fmt::Debug for FontCache {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Keep `Document`'s Debug output from linking the whole `Font`/CMap
        // formatting tree into the wasm module.
        formatter
            .debug_struct("FontCache")
            .field("len", &self.entries.len())
            .finish()
    }
}
impl FontCache {
    /// An empty cache.
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
    /// Drop every cached font.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
    /// The parsed font cached for `id`, if any.
    fn get(&self, id: ObjectId) -> Option<Arc<Font>> {
        self.entries
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, font)| Arc::clone(font))
    }
    /// Cache `font` for `id` while the cache has room.
    fn insert(&mut self, id: ObjectId, font: Arc<Font>) {
        if let Some((_, cached)) = self.entries.iter_mut().find(|(key, _)| *key == id) {
            *cached = font;
        } else if self.entries.len() < MAX_CACHED_FONTS {
            self.entries.push((id, font));
        }
    }
}
/// A simple font's `/Widths` (1/1000 em) and descriptor `/MissingWidth` (9.2.4).
/// The renderer keeps the same table (`crates/pdf2-render/src/walk.rs`); the
/// extractor uses it for line boxes and per-character hit rectangles.
#[derive(Debug, Clone, Default, PartialEq)]
struct SimpleWidths {
    first: i64,
    widths: Vec<f64>,
    missing: f64,
}
impl SimpleWidths {
    /// The advance for `code`, in em, or `None` when the table says nothing.
    fn advance(&self, code: u8) -> Option<f64> {
        let index = i64::from(code) - self.first;
        let width = usize::try_from(index)
            .ok()
            .and_then(|index| self.widths.get(index))
            .copied()
            .or_else(|| (self.missing > 0.0).then_some(self.missing))?;
        Some(width / 1000.0)
    }
}
/// A character code packed big-endian into a `u32`.
fn pack(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0_u32, |value, &byte| (value << 8) | u32::from(byte))
}
/// The text state and the glyph mapping needed to read a page.
struct TextInterpreter<'a> {
    document: &'a Document,
    resources: Option<&'a Dictionary>,
    fonts: Vec<(Vec<u8>, Arc<Font>)>,
    font: Option<Arc<Font>>,
    leading: f64,
    /// Font size from `Tf`, needed to turn a pen position into an em.
    size: f64,
    /// `Tc`, `Tw`, `Tz` and `Ts` from the graphics state (`9.3.3`, `8.4.1`).
    char_spacing: f64,
    word_spacing: f64,
    horizontal_scale: f64,
    rise: f64,
    /// Current text line origin, in text space.
    line_x: f64,
    line_y: f64,
    /// Where the pen is after the text shown since the line was placed.
    pen_x: f64,
    /// Vertical pen position, down the line when the font writes vertically.
    pen_y: f64,
    /// Whether the current font writes vertically.
    vertical: bool,
    /// Whether `pen_x` is meaningful for the current font.
    pen_tracked: bool,
    /// Whether a positioning operator moved the pen to the line origin.
    pen_positioned: bool,
    /// Lines in the order they were painted; sorted for the result.
    lines: Vec<Line>,
    /// Current transform matrix, saved and restored by `q`/`Q` (`8.4.4`, `8.4.2`).
    ctm: Matrix,
    /// The `q` stack: CTM plus the text state parameters `q`/`Q` save (`8.4.1`).
    ctm_stack: Vec<state::Saved>,
    /// The text matrix, which `BT` resets and `Tm`/`Td`/`TD`/`T*` move (`9.4.2`).
    text_matrix: Matrix,
    /// The open marked-content sequences — a stack, because `BDC` nests.
    captures: Vec<Marked>,
    /// Whether to record each character's advance. Off for extraction, which pays
    /// for every allocation; on for a caller that needs a run's geometry.
    positions: bool,
}
/// One open marked-content sequence, as far as extraction is concerned.
///
/// `/ActualText` (`14.9.4`) and `/Artifact` (`14.8.2.2.2`) are the two tags that
/// change what the text means: the first replaces the codes, the second says there
/// are no characters here at all — a running header, a page number, an OCR overlay
/// a scanner drew over an image.
enum Marked {
    /// A sequence extraction reads normally.
    Plain,
    /// A sequence whose `/ActualText` replaces whatever the codes say.
    Text(Capture),
    /// A sequence tagged `/Artifact`: furniture, not content.
    Artifact,
}
/// One `/ActualText` sequence being collected.
struct Capture {
    /// The line it belongs to, once its first glyph has placed one.
    line: Option<usize>,
    /// Where in that line's text the replacement goes, in characters.
    offset: usize,
    /// What the writer says the content means.
    text: String,
}
impl<'a> TextInterpreter<'a> {
    fn new(document: &'a Document, resources: Option<&'a Dictionary>) -> Self {
        Self {
            document,
            resources,
            fonts: Vec::new(),
            font: None,
            leading: 0.0,
            size: 0.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scale: 1.0,
            rise: 0.0,
            line_x: 0.0,
            line_y: 0.0,
            pen_x: 0.0,
            pen_y: 0.0,
            vertical: false,
            pen_tracked: false,
            pen_positioned: true,
            lines: Vec::new(),
            ctm: Matrix::IDENTITY,
            ctm_stack: Vec::new(),
            text_matrix: Matrix::IDENTITY,
            captures: Vec::new(),
            positions: false,
        }
    }
    /// Record each character's advance as well as the line's total.
    fn with_positions(mut self) -> Self {
        self.positions = true;
        self
    }
    fn run(mut self, content: &[u8]) -> Result<Vec<Line>> {
        let mut parser = Parser::new(content);
        let mut operands: Vec<Object> = Vec::with_capacity(8);
        loop {
            match parser.next_content_item()? {
                ContentItem::Eof => break,
                ContentItem::Operator(keyword) => {
                    self.execute(keyword, &mut operands, &mut parser)?;
                    operands.clear();
                    continue;
                }
                ContentItem::Buffered => match parser.peek_token()? {
                    Token::Eof => break,
                    Token::Keyword(_) => {
                        let keyword = match parser.next_token()? {
                            Token::Keyword(keyword) => keyword,
                            _ => return Err(Error::malformed("content-stream operator")),
                        };
                        self.execute(&keyword, &mut operands, &mut parser)?;
                        operands.clear();
                        continue;
                    }
                    _ => {}
                },
                ContentItem::Operand => {}
            }
            if operands.len() >= MAX_OPERANDS {
                return Err(Error::TooMany {
                    what: "content operands",
                    limit: MAX_OPERANDS,
                });
            }
            let object = parser.parse_object()?;
            operands.push(object);
        }
        Ok(self.ordered_lines())
    }
    /// The painted lines, ordered for a reader rather than for the painter.
    ///
    /// Descending `y` is top to bottom in default user space; `x` breaks ties so
    /// that a line's fragments stay left to right. A page with several columns
    /// sorts left-to-right within a band — an approximation this crate states in
    /// the ADR rather than guesses at with a layout engine.
    fn ordered_lines(mut self) -> Vec<Line> {
        self.lines.retain(|line| !line.text.is_empty());
        self.lines.sort_by(|left, right| {
            right
                .y
                .partial_cmp(&left.y)
                .unwrap_or(core::cmp::Ordering::Equal)
                .then(
                    left.x
                        .partial_cmp(&right.x)
                        .unwrap_or(core::cmp::Ordering::Equal),
                )
        });
        self.lines
    }
    /// The line at the current text position, created on first use.
    fn line(&mut self) -> Result<&mut Line> {
        let index = self.line_index()?;
        Ok(&mut self.lines[index])
    }
    /// The index of the line at the current text position, created on first use.
    fn line_index(&mut self) -> Result<usize> {
        let vertical = self.vertical;
        let (line_x, line_y) = (self.line_x, self.line_y);
        let same_line = |line: &Line, vertical: bool, x: f64, y: f64| {
            line.vertical == vertical
                && if vertical {
                    difference(line.x, x) <= LINE_TOLERANCE
                } else {
                    difference(line.y, y) <= LINE_TOLERANCE
                }
        };
        if let Some(last) = self.lines.last()
            && same_line(last, vertical, line_x, line_y)
        {
            return Ok(self.lines.len() - 1);
        }
        if let Some(index) = self
            .lines
            .iter()
            .position(|line| same_line(line, vertical, line_x, line_y))
        {
            return Ok(index);
        }
        if self.lines.len() >= MAX_LINES {
            return Err(Error::TooMany {
                what: "text lines on a page",
                limit: MAX_LINES,
            });
        }
        self.lines.push(Line {
            x: line_x,
            y: line_y,
            text: String::new(),
            matrix: self.text_matrix.multiply(self.ctm),
            size: self.size,
            rise: self.rise,
            horizontal_scale: if vertical { 1.0 } else { self.horizontal_scale },
            vertical,
            advance: 0.0,
            leading: 0.0,
            advances: Vec::new(),
        });
        Ok(self.lines.len() - 1)
    }

    /// `BMC`/`BDC`: the tag decides what the sequence means, the properties may say
    /// more (`14.6`, `14.8.2.2.2`, `14.9.4`).
    ///
    /// The replacement is remembered rather than substituted immediately, because
    /// the text it replaces is only known once the sequence closes — and a
    /// ligature glyph is exactly one code whose text is two characters.
    fn enter_marked(&mut self, tag: Option<&Object>, properties: Option<&Object>) -> Result<()> {
        if self.captures.len() >= MAX_STATE_DEPTH {
            return Err(Error::TooMany {
                what: "marked-content nesting",
                limit: MAX_STATE_DEPTH,
            });
        }
        if let Some(Object::Name(name)) = tag
            && name == b"Artifact"
        {
            self.captures.push(Marked::Artifact);
            return Ok(());
        }
        let mut capture = None;
        if let Some(properties) = properties
            && let Some(dict) = self.marked_properties(properties)?
            && let Some(value) = dict.get(b"ActualText")
            && let Some(text) = self.resolve_actual_text(value)?
        {
            capture = Some(Capture {
                line: None,
                offset: 0,
                text,
            });
        }
        self.captures.push(match capture {
            Some(capture) => Marked::Text(capture),
            None => Marked::Plain,
        });
        Ok(())
    }

    /// `EMC`: put the sequence's text where the codes' own text would have gone.
    /// Whether the innermost open sequence worth reading is an artefact.
    ///
    /// A `/Plain` sequence does not answer for itself: nested inside an `/Artifact`
    /// it is still furniture, which is why the search runs through every open
    /// entry rather than stopping at the first one.
    fn inside_artifact(&self) -> bool {
        self.captures
            .iter()
            .any(|marked| matches!(marked, Marked::Artifact))
    }

    /// Whether an `/ActualText` sequence is open; its codes are replaced, so
    /// no synthetic space from a `TJ` adjustment inside it may reach the line.
    fn inside_text_capture(&self) -> bool {
        self.captures
            .iter()
            .any(|marked| matches!(marked, Marked::Text(_)))
    }

    fn leave_marked(&mut self) {
        let Some(Marked::Text(capture)) = self.captures.pop() else {
            return;
        };
        let Some(index) = capture.line else {
            return;
        };
        let Some(line) = self.lines.get_mut(index) else {
            return;
        };
        let at = char_to_byte(&line.text, capture.offset);
        line.text.insert_str(at, &capture.text);
    }

    fn execute(
        &mut self,
        operator: &[u8],
        operands: &mut [Object],
        parser: &mut Parser<'_>,
    ) -> Result<()> {
        match operator {
            b"BT" => {
                (self.line_x, self.line_y, self.pen_x, self.pen_y) = (0.0, 0.0, 0.0, 0.0);
                self.text_matrix = Matrix::IDENTITY;
            }
            b"ET" => {}
            b"Tf" => {
                let size = number(operands.get(1));
                let name = match operands.first_mut() {
                    Some(Object::Name(name)) => core::mem::take(name),
                    _ => return Err(Error::malformed("/Tf needs a font name")),
                };
                self.size = size;
                self.font = Some(self.load_font(name)?);
                self.vertical = self.font.as_ref().is_some_and(|font| font.is_vertical());
                self.pen_tracked = self
                    .font
                    .as_ref()
                    .is_some_and(|font| font.tracks_advances());
            }
            b"Td" | b"TD" => {
                let tx = number(operands.first());
                let ty = number(operands.get(1));
                let previous_x = self.line_x;
                let previous_y = self.line_y;
                self.line_x += tx;
                self.line_y += ty;
                self.text_matrix = Matrix {
                    e: self.text_matrix.e + tx * self.text_matrix.a + ty * self.text_matrix.c,
                    f: self.text_matrix.f + tx * self.text_matrix.b + ty * self.text_matrix.d,
                    ..self.text_matrix
                };
                // A move along the line leaves the pen where the text stopped,
                // which is what lets a gap become a space; a move down (or to
                // another column in vertical writing) starts a new line, so the
                // pen starts there.
                if self.vertical {
                    if difference(previous_x, self.line_x) > LINE_TOLERANCE {
                        self.pen_y = self.line_y;
                    }
                } else if difference(previous_y, self.line_y) > LINE_TOLERANCE {
                    self.pen_x = self.line_x;
                }
                self.pen_positioned = true;
                if operator == b"TD" {
                    self.leading = -ty;
                }
            }
            b"T*" => self.next_line(),
            b"TL" => {
                self.leading = number(operands.first());
            }
            b"q" => {
                if self.ctm_stack.len() >= MAX_STATE_DEPTH {
                    return Err(Error::TooMany {
                        what: "saved graphics states",
                        limit: MAX_STATE_DEPTH,
                    });
                }
                self.save_state();
            }
            b"Q" => self.restore_state(),
            b"cm" => {
                let matrix = Matrix {
                    a: number(operands.first()),
                    b: number(operands.get(1)),
                    c: number(operands.get(2)),
                    d: number(operands.get(3)),
                    e: number(operands.get(4)),
                    f: number(operands.get(5)),
                };
                // `8.4.4`: the new matrix is concatenated to the current one, so it
                // is applied to the coordinates *before* it.
                self.ctm = self.ctm.multiply(matrix);
            }
            b"Tm" => {
                // The translation is what places the line; the linear part is what
                // sizes it, and `spans()` needs both (`ADR 0008`).
                self.text_matrix = Matrix {
                    a: number(operands.first()),
                    b: number(operands.get(1)),
                    c: number(operands.get(2)),
                    d: number(operands.get(3)),
                    e: number(operands.get(4)),
                    f: number(operands.get(5)),
                };
                let previous_x = self.line_x;
                let previous_y = self.line_y;
                self.line_x = number(operands.get(4));
                self.line_y = number(operands.get(5));
                if self.vertical {
                    if difference(previous_x, self.line_x) > LINE_TOLERANCE {
                        self.pen_y = self.line_y;
                    }
                } else if difference(previous_y, self.line_y) > LINE_TOLERANCE {
                    self.pen_x = self.line_x;
                }
                self.pen_positioned = true;
            }
            b"Tc" => self.char_spacing = number(operands.first()),
            b"Tw" => self.word_spacing = number(operands.first()),
            b"Tz" => self.horizontal_scale = number(operands.first()) / 100.0,
            b"Ts" => self.rise = number(operands.first()),
            b"Tj" => {
                if let Some(Object::String(string)) = operands.first() {
                    self.show(string.as_bytes())?;
                }
            }
            b"'" => {
                self.next_line();
                if let Some(Object::String(string)) = operands.first() {
                    self.show(string.as_bytes())?;
                }
            }
            b"\"" => {
                // Set word and character spacing, then show on the next line (`9.4.3`).
                self.word_spacing = number(operands.first());
                self.char_spacing = number(operands.get(1));
                self.next_line();
                if let Some(Object::String(string)) = operands.get(2) {
                    self.show(string.as_bytes())?;
                }
            }
            b"TJ" => {
                if let Some(Object::Array(items)) = operands.first() {
                    for item in items {
                        match item {
                            Object::String(string) => self.show(string.as_bytes())?,
                            Object::Integer(adjustment) => self.adjust(*adjustment as f64)?,
                            Object::Real(adjustment) => self.adjust(*adjustment)?,
                            _ => return Err(Error::malformed("unsupported /TJ array entry")),
                        }
                    }
                }
            }
            b"BDC" | b"BMC" => {
                let properties = if operator == b"BDC" {
                    operands.get(1)
                } else {
                    None
                };
                self.enter_marked(operands.first(), properties)?;
            }
            b"EMC" => self.leave_marked(),
            b"BI" => {
                // Inline images are opaque data; text cannot hide inside them,
                // so skip to the `EI` that closes them.
                skip_inline_image(parser)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Move to the next line: `T*`, `'` and `"` share the translation (`9.4.2`, `9.4.3`).
    fn next_line(&mut self) {
        self.line_y -= self.leading;
        if self.vertical {
            self.pen_y = self.line_y;
        } else {
            self.pen_x = self.line_x;
        }
        self.text_matrix = Matrix {
            e: self.text_matrix.e - self.leading * self.text_matrix.c,
            f: self.text_matrix.f - self.leading * self.text_matrix.d,
            ..self.text_matrix
        };
    }

    fn adjust(&mut self, adjustment: f64) -> Result<()> {
        if self.vertical {
            // `9.4.4`: in vertical writing `ty = -Tj/1000 * Tfs`; a positive
            // adjustment moves the next glyph down, and a wide one is a word gap.
            let forward = -adjustment / 1000.0 * self.size;
            if self.inside_artifact() || self.inside_text_capture() {
                if self.pen_tracked {
                    self.pen_y += forward;
                }
                return Ok(());
            }
            if adjustment >= WORD_GAP {
                let space = (-forward).max(0.0);
                let line = self.line()?;
                if !line.text.is_empty() && !line.text.ends_with(' ') {
                    line.text.push(' ');
                    line.advances.push(space);
                }
            }
            if self.pen_tracked {
                self.pen_y += forward;
            }
            return Ok(());
        }
        // `9.4.4`: the adjustment is scaled by `Tz`, like a glyph advance.
        let shift = adjustment / 1000.0 * self.size * self.horizontal_scale;
        // Inside an artefact or `/ActualText` the pen still moves and nothing
        // is written to the line.
        if self.inside_artifact() || self.inside_text_capture() {
            if self.pen_tracked {
                self.pen_x -= shift;
            }
            return Ok(());
        }
        // Positive values move the pen left, so a wide negative adjustment is
        // how writers usually encode a space inside a `TJ` array. Every
        // adjustment, however small or positive, still moves the pen.
        if -adjustment >= WORD_GAP {
            let space = (-shift).max(0.0);
            let line = self.line()?;
            if !line.text.is_empty() && !line.text.ends_with(' ') {
                line.text.push(' ');
                line.advances.push(space);
            }
        }
        if self.pen_tracked {
            // A positive adjustment moves the pen left, so the sign is inverted.
            self.pen_x -= shift;
        }
        Ok(())
    }

    /// The pen advance of `bytes` in `show`, without creating a line's text.
    fn run_width(&self, bytes: &[u8]) -> f64 {
        let Some(font) = self.font.as_ref() else {
            return 0.0;
        };
        let (size, char_spacing, word_spacing, scale) = (
            self.size,
            self.char_spacing,
            self.word_spacing,
            self.horizontal_scale,
        );
        let vertical = self.vertical;
        if self.positions {
            let (_, raw) = font.pieces(bytes);
            let mut advance = 0.0;
            for (_, em, word) in raw {
                let base = em * size + char_spacing + if word { word_spacing } else { 0.0 };
                if vertical {
                    advance -= base;
                } else {
                    advance += base * scale;
                }
            }
            advance
        } else {
            let (_, em, codes, spaces) = font.decode(bytes);
            if vertical {
                -(em * size + char_spacing * codes as f64 + word_spacing * spaces as f64)
            } else {
                (em * size + char_spacing * codes as f64 + word_spacing * spaces as f64) * scale
            }
        }
    }

    fn show(&mut self, bytes: &[u8]) -> Result<()> {
        if self.font.is_none() {
            return Ok(());
        }
        let (size, char_spacing, word_spacing, scale) = (
            self.size,
            self.char_spacing,
            self.word_spacing,
            self.horizontal_scale,
        );
        let vertical = self.vertical;
        let tracked = self.pen_tracked;
        let positions = self.positions;
        let (start, gap) = if vertical {
            let start = if self.pen_positioned {
                self.line_y
            } else {
                self.pen_y
            };
            let gap = tracked
                && self.size > 0.0
                && self.pen_positioned
                && start < self.pen_y - 0.25 * self.size;
            (start, gap)
        } else {
            let start = if self.pen_positioned {
                self.line_x
            } else {
                self.pen_x
            };
            let gap = tracked
                && self.size > 0.0
                && self.pen_positioned
                && start > self.pen_x + 0.25 * self.size;
            (start, gap)
        };
        // A run placed well right of (or below, in vertical writing) where the pen
        // stopped is a visible gap; only fonts with known widths are trusted, with a
        // quarter em as the threshold.
        // `/Artifact` is furniture, not content (`14.8.2.2.2`): the glyphs still
        // move the pen, so a later run on the same line lands where the paint is,
        // but no character is kept — and no line is created for a header that sits
        // above a page which would then look like it starts with a blank line.
        if self.inside_artifact() {
            let width = self.run_width(bytes);
            if tracked {
                if vertical {
                    self.pen_y = start - width;
                } else {
                    self.pen_x = start + width;
                }
                self.pen_positioned = false;
            }
            return Ok(());
        }
        // `/ActualText` replaces what the codes say: the glyphtext still places the
        // line and moves the pen, but the characters are dropped here and the
        // writer's own string is inserted when `EMC` arrives.
        let active = self.captures.iter().rev().find_map(|marked| match marked {
            Marked::Text(capture) => Some(capture),
            _ => None,
        });
        let inside_has_line = active.is_some_and(|capture| capture.line.is_some());
        let capturing = active.is_some();
        if capturing {
            let width = self.run_width(bytes);
            let index = self.line_index()?;
            let offset = self.lines[index].text.chars().count();
            if !inside_has_line
                && let Some(slot) = self
                    .captures
                    .iter_mut()
                    .rev()
                    .find_map(|marked| match marked {
                        Marked::Text(capture) => Some(capture),
                        _ => None,
                    })
            {
                slot.line = Some(index);
                slot.offset = offset;
            }
            if tracked {
                if vertical {
                    self.pen_y = start - width;
                } else {
                    self.pen_x = start + width;
                }
                self.pen_positioned = false;
            }
            return Ok(());
        }
        let gap_width = if vertical {
            (self.pen_y - start).max(0.0)
        } else {
            (start - self.pen_x).max(0.0)
        };
        let index = self.line_index()?;
        let (advance, pieces) = {
            let Some(font) = self.font.as_ref() else {
                return Ok(());
            };
            let line = &mut self.lines[index];
            if gap && !line.text.is_empty() && !line.text.ends_with(' ') {
                line.text.push(' ');
                line.advances.push(gap_width);
            }
            // Where this run's first character lands relative to the line origin:
            // the difference from the previous advances is kerning (or a position
            // move), and belongs to the last character so later origins stay right.
            let origin = if vertical {
                line.y - start
            } else {
                start - line.x
            };
            if positions
                && !line.text.is_empty()
                && line.advances.len() == line.text.chars().count()
            {
                let delta = origin - (line.leading + line.advances.iter().sum::<f64>());
                if let Some(last) = line.advances.last_mut() {
                    *last += delta;
                }
            }
            if positions {
                let raw = font.pieces_into(bytes, &mut line.text);
                let mut pieces = Vec::with_capacity(raw.len());
                let mut advance = 0.0;
                for (characters, em, word) in raw {
                    let base = em * size + char_spacing + if word { word_spacing } else { 0.0 };
                    let step = if vertical {
                        advance -= base;
                        -base
                    } else {
                        let step = base * scale;
                        advance += step;
                        step
                    };
                    pieces.push((characters, step));
                }
                (advance, Some(pieces))
            } else {
                let (em, codes, spaces) = font.decode_into(bytes, &mut line.text);
                let advance = if vertical {
                    -(em * size + char_spacing * codes as f64 + word_spacing * spaces as f64)
                } else {
                    (em * size + char_spacing * codes as f64 + word_spacing * spaces as f64) * scale
                };
                (advance, None)
            }
        };
        let width = advance;
        // One entry per character; a code's advance is shared among its characters.
        if let Some(pieces) = &pieces
            && advance > 0.0
            && let Some(line) = self.lines.get_mut(index)
        {
            for (characters, step) in pieces {
                if *characters == 0 {
                    if let Some(last) = line.advances.last_mut() {
                        *last += *step;
                    } else {
                        line.leading += *step;
                    }
                } else {
                    let each = step / *characters as f64;
                    line.advances
                        .extend(core::iter::repeat_n(each, *characters));
                }
            }
        }
        if tracked {
            if vertical {
                self.pen_y = start - width;
                self.pen_positioned = false;
                if let Some(line) = self.lines.get_mut(index) {
                    line.advance = line.advance.max(line.y - self.pen_y);
                }
            } else {
                self.pen_x = start + width;
                self.pen_positioned = false;
                if let Some(line) = self.lines.get_mut(index) {
                    line.advance = line.advance.max(self.pen_x - line.x);
                }
            }
        } else if width > 0.0
            && let Some(line) = self.lines.get_mut(index)
        {
            line.advance = width;
        }
        Ok(())
    }

    /// A simple font's `/Widths` and its descriptor's `/MissingWidth` (9.2.4),
    /// when they state a real advance; a font that states neither returns `None`.
    fn simple_widths(&self, dict: &Dictionary) -> Result<Option<SimpleWidths>> {
        let first = match dict.get(b"FirstChar") {
            Some(Object::Integer(first)) => *first,
            _ => 0,
        };
        let missing = dict
            .get(b"FontDescriptor")
            .map(|descriptor| self.document.resolve(Some(descriptor)))
            .transpose()?
            .flatten()
            .and_then(|descriptor| match descriptor {
                Object::Dictionary(descriptor) => descriptor.get(b"MissingWidth").cloned(),
                _ => None,
            })
            .and_then(|value| value.as_real())
            .unwrap_or(0.0);
        let entries = match dict.get(b"Widths") {
            Some(entries) => self.document.resolve(Some(entries))?,
            None => None,
        };
        let mut widths = Vec::new();
        if let Some(Object::Array(entries)) = entries {
            widths.reserve(entries.len());
            for entry in &entries {
                let value = self.document.resolve(Some(entry))?.unwrap_or(Object::Null);
                widths.push(value.as_real().unwrap_or(0.0));
            }
        }
        let stated = missing > 0.0 || widths.iter().any(|width| *width != 0.0);
        Ok(stated.then_some(SimpleWidths {
            first,
            widths,
            missing,
        }))
    }

    /// A Type0 font: its encoding, `/ToUnicode` map and widths.
    ///
    /// The encoding may be Identity, a shipped predefined CMap name, or an
    /// embedded CMap stream. An unshipped name and a stream with no text source
    /// are refused by name rather than guessed.
    fn composite_font(&self, dict: &Dictionary) -> Result<Font> {
        match dict.get(b"Encoding") {
            Some(Object::Name(name)) if name == b"Identity-H" || name == b"Identity-V" => {
                let vertical = name == b"Identity-V";
                let Some(to_unicode) = dict.get(b"ToUnicode") else {
                    return Err(Error::Unsupported {
                        what: "composite (Type0) fonts without a /ToUnicode map",
                    });
                };
                let Object::Reference(id) = to_unicode else {
                    return Err(Error::Unsupported {
                        what: "a direct /ToUnicode stream",
                    });
                };
                let map = crate::cmap::ToUnicode::parse(&self.document.stream_data(*id)?)?;
                self.composite(dict, CodeMap::ToUnicode(map), vertical)
            }
            Some(Object::Name(name)) => {
                // A predefined CMap is data: when we ship it, the encoding is
                // readable; when we do not, the name says which one is missing.
                if let Some(predefined) = crate::cmap::Predefined::by_name(name) {
                    let vertical = predefined.vertical;
                    return self.composite(dict, CodeMap::Predefined(predefined), vertical);
                }
                Err(Error::Unsupported {
                    what: "CMap-encoded composite (Type0) fonts",
                })
            }
            Some(Object::Reference(id)) => {
                let data = self.document.stream_data(*id)?;
                self.embedded_font(dict, &data)
            }
            Some(Object::Stream(stream)) => {
                let data = self.document.decode_stream(stream)?;
                self.embedded_font(dict, &data)
            }
            _ => Err(Error::Unsupported {
                what: "composite (Type0) fonts without an /Encoding",
            }),
        }
    }

    /// Assemble a composite font from its parsed code map and writing mode.
    fn composite(&self, dict: &Dictionary, map: CodeMap, encoding_vertical: bool) -> Result<Font> {
        let descendant = self.descendant_of(dict)?;
        let descendant_vertical = match descendant.as_ref() {
            Some(descendant) => VerticalMetrics::descendant_vertical(self.document, descendant)?,
            None => false,
        };
        let vertical = if encoding_vertical || descendant_vertical {
            Some(match descendant.as_ref() {
                Some(descendant) => VerticalMetrics::parse(self.document, descendant)?,
                None => VerticalMetrics::default(),
            })
        } else {
            None
        };
        Ok(Font::Composite {
            map,
            widths: self.widths_of(descendant.as_ref())?,
            vertical,
        })
    }

    /// A Type0 font whose `/Encoding` is an embedded CMap stream.
    ///
    /// The CMap's code space splits the shown bytes; text comes from
    /// `/ToUnicode` when present, otherwise from the `usecmap` base's predefined
    /// table. Without either, the font is refused by name.
    fn embedded_font(&self, dict: &Dictionary, data: &[u8]) -> Result<Font> {
        let cmap = crate::cmap_encoding::EncodingCMap::parse(data)?;
        let vertical = cmap.vertical();
        let to_unicode = match dict.get(b"ToUnicode") {
            None => None,
            Some(Object::Reference(id)) => Some(crate::cmap::ToUnicode::parse(
                &self.document.stream_data(*id)?,
            )?),
            Some(_) => {
                return Err(Error::Unsupported {
                    what: "a direct /ToUnicode stream",
                });
            }
        };
        if to_unicode.is_none() && !cmap.has_text_table() {
            return Err(Error::Unsupported {
                what: "embedded CMap-encoded composite (Type0) fonts",
            });
        }
        self.composite(
            dict,
            CodeMap::Encoding {
                cmap: alloc::boxed::Box::new(cmap),
                to_unicode,
            },
            vertical,
        )
    }

    /// The first `/DescendantFonts` entry, when it is a dictionary.
    fn descendant_of(&self, dict: &Dictionary) -> Result<Option<Dictionary>> {
        let Some(descendants) = dict.get(b"DescendantFonts") else {
            return Ok(None);
        };
        let descendants = self
            .document
            .resolve(Some(descendants))?
            .unwrap_or(Object::Null);
        let Object::Array(descendants) = descendants else {
            return Err(Error::Malformed {
                what: "/DescendantFonts must be an array",
                offset: None,
            });
        };
        let Some(first) = descendants.first() else {
            return Ok(None);
        };
        let first = self.document.resolve(Some(first))?.unwrap_or(Object::Null);
        Ok(match first {
            Object::Dictionary(descendant) => Some(descendant),
            _ => None,
        })
    }

    /// `/W` and `/DW` from the already-resolved descendant CIDFont dictionary (9.7.4.3).
    fn widths_of(&self, descendant: Option<&Dictionary>) -> Result<Widths> {
        let mut widths = Widths {
            default: 1000.0,
            runs: Vec::new(),
        };
        let Some(descendant) = descendant else {
            return Ok(widths);
        };
        if let Some(default) = descendant.get(b"DW") {
            widths.default = resolved_number(self.document, Some(default))?;
        }
        let Some(w_array) = descendant.get(b"W") else {
            return Ok(widths);
        };
        let w_array = self
            .document
            .resolve(Some(w_array))?
            .unwrap_or(Object::Null);
        let Object::Array(items) = w_array else {
            return Err(Error::Malformed {
                what: "/W must be an array",
                offset: None,
            });
        };
        let mut index = 0;
        while index < items.len() {
            let Some(first) = resolved_integer(self.document, items.get(index))? else {
                return Err(Error::Malformed {
                    what: "/W entries start with a CID",
                    offset: None,
                });
            };
            let first = u32::try_from(first).map_err(|_| Error::Malformed {
                what: "/W CIDs must not be negative",
                offset: None,
            })?;
            let next = match items.get(index + 1) {
                Some(item) => self.document.resolve(Some(item))?.unwrap_or(Object::Null),
                None => Object::Null,
            };
            match next {
                Object::Array(list) => {
                    let mut run = Vec::with_capacity(list.len());
                    for item in &list {
                        run.push(resolved_number(self.document, Some(item))?);
                    }
                    let last = first.saturating_add(
                        u32::try_from(run.len().saturating_sub(1)).unwrap_or(u32::MAX),
                    );
                    widths.runs.push((first, last, run));
                    index += 2;
                }
                Object::Integer(last) => {
                    let width = resolved_number(self.document, items.get(index + 2))?;
                    let last = u32::try_from(last).map_err(|_| Error::Malformed {
                        what: "/W CIDs must not be negative",
                        offset: None,
                    })?;
                    widths.runs.push((first, last, alloc::vec![width]));
                    index += 3;
                }
                _ => {
                    return Err(Error::Malformed {
                        what: "/W entry is neither an array nor a range",
                        offset: None,
                    });
                }
            }
        }
        widths.runs.sort_by_key(|(first, ..)| *first);
        Ok(widths)
    }

    fn encoding_of(&self, dict: &Dictionary) -> Result<Encoding> {
        let Some(encoding_object) = dict.get(b"Encoding") else {
            return Ok(Encoding::standard());
        };
        let encoding_object = self
            .document
            .resolve(Some(encoding_object))?
            .unwrap_or(Object::Null);
        let mut encoding = match &encoding_object {
            Object::Dictionary(dict) => match dict.get(b"BaseEncoding") {
                Some(base) => match self.document.resolve(Some(base))?.unwrap_or(Object::Null) {
                    Object::Name(name) => Encoding::from_name(&name),
                    _ => Encoding::standard(),
                },
                None => Encoding::standard(),
            },
            _ => Encoding::from_object(Some(&encoding_object))?,
        };
        if let Object::Dictionary(differences) = &encoding_object
            && let Some(differences) = differences.get(b"Differences")
        {
            content_cmap::apply_encoding_differences(self.document, &mut encoding, differences)?;
        }
        Ok(encoding)
    }
}

/// Skip inline image data: everything up to the `EI` operator.
fn skip_inline_image(parser: &mut Parser<'_>) -> Result<()> {
    let search = parser.raw_position();
    let found = parser
        .content()
        .get(search..)
        .and_then(|rest| find_operator(rest, b"EI"))
        .ok_or(Error::malformed("inline image without a closing EI"))?;
    parser.seek(search + found + 2);
    Ok(())
}

/// Find `needle` as a whole operator: preceded by whitespace or a delimiter.
fn find_operator(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if &haystack[index..index + needle.len()] == needle {
            let before_ok = index == 0
                || crate::lexer::is_whitespace(haystack[index - 1])
                || crate::lexer::is_delimiter(haystack[index - 1]);
            let after = index + needle.len();
            let after_ok = after >= haystack.len()
                || crate::lexer::is_whitespace(haystack[after])
                || crate::lexer::is_delimiter(haystack[after]);
            if before_ok && after_ok {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

/// `|left - right|` without the `std`-only `f64::abs`.
fn difference(left: f64, right: f64) -> f64 {
    if left >= right {
        left - right
    } else {
        right - left
    }
}

fn number(operand: Option<&Object>) -> f64 {
    match operand {
        Some(Object::Integer(value)) => *value as f64,
        Some(Object::Real(value)) => *value,
        _ => 0.0,
    }
}

fn resolved_number(document: &Document, operand: Option<&Object>) -> Result<f64> {
    let Some(operand) = operand else {
        return Ok(0.0);
    };
    let operand = document.resolve(Some(operand))?.unwrap_or(Object::Null);
    Ok(number(Some(&operand)))
}

fn resolved_integer(document: &Document, operand: Option<&Object>) -> Result<Option<i64>> {
    let Some(operand) = operand else {
        return Ok(None);
    };
    let operand = document.resolve(Some(operand))?.unwrap_or(Object::Null);
    Ok(operand.as_integer())
}

/// One line of text with the rectangle it occupies, in page space.
///
/// A *line* box, not a glyph box ([ADR 0008](../docs/adr/0008-positioned-text.md)):
/// selection highlights and search hits are unions of these, and a caller that
/// needs per-character rectangles can split `text` by its advances.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSpan {
    /// The line's text, exactly as [`Document::extract_text`] reports it.
    pub text: String,
    /// Where the line sits on the page, after the CTM and the text matrix.
    pub bounds: Rect,
}

/// One match of a needle: the characters it names, where the line sits, and the
/// rectangle of the match itself.
///
/// [`SearchHit`] carries the line's box, because a hit was a line in the first
/// model; this carries the rectangle of the matched characters, derived from the
/// glyph advances the document states. It is a separate type rather than new fields
/// on `SearchHit` so that no caller's struct literal breaks: the change is additive,
/// which is what keeps it a minor release.
///
/// The rectangle is the *document's* view of the characters. Where a reader
/// substitutes a font — `pdf2-render` paints its built-in alphabet for a base-14
/// font — the painted advance differs (0.5 em stated against 6/9 em painted on
/// `tests/fixtures/text.pdf`), so a rendered highlight still has to follow the
/// glyphs the renderer placed.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchMatch {
    /// The matched text, as the page carries it.
    pub text: String,
    /// The line's box, for a caller that wants the whole line.
    pub line: Rect,
    /// The rectangle of the matched characters.
    pub bounds: Rect,
    /// Where the match starts in the line's text, in characters.
    pub start: usize,
    /// Where it ends, exclusive, in characters.
    pub end: usize,
}

/// One page's matches: a needle found on a page, with where each one sits.
#[derive(Debug, Clone, PartialEq)]
pub struct PageMatches {
    /// The page, counting from zero as [`Document::page`] does.
    pub page: usize,
    /// The matches on that page, left to right and top to bottom.
    pub matches: Vec<SearchMatch>,
}

/// One page's search hits: a needle found on a page, with where it was found.
#[derive(Debug, Clone, PartialEq)]
pub struct PageHits {
    /// The page, counting from zero as [`Document::page`] does.
    pub page: usize,
    /// The hits on that page, left to right and top to bottom.
    pub hits: Vec<SearchHit>,
}

/// One occurrence of a search needle.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    /// The matched text, as the page carries it — the needle's own case is not
    /// substituted, so a caller can highlight what is really there.
    pub text: String,
    /// The line's box on the page. Per-character rectangles need per-glyph
    /// advances, which extraction does not collect yet; a line box is honest about
    /// that and is what a find box highlights.
    pub bounds: Rect,
}

impl Line {
    /// The line's box in page space, or `None` when it cannot be placed.
    /// The rectangle the characters `[start, end)` occupy, in the page space the
    /// line's matrix puts them in.
    ///
    /// The advances are the ones the document states (round 1); a font that states
    /// none falls back to the half-em estimate, spread evenly, so the rectangle is
    /// always inside the line's own box.
    fn bounds_of(&self, start: usize, end: usize) -> Rect {
        let characters = self.text.chars().count();
        let end = end.min(characters);
        let start = start.min(end);
        let total = if self.advance > 0.0 {
            self.advance
        } else {
            self.size * 0.5 * characters as f64 * self.horizontal_scale
        };
        let x_at = |index: usize| -> f64 {
            if self.advances.len() == characters && characters > 0 {
                self.leading + self.advances[..index].iter().sum::<f64>()
            } else if characters > 0 {
                total * index as f64 / characters as f64
            } else {
                0.0
            }
        };
        let matrix = self.matrix;
        let left = x_at(start);
        let right = x_at(end);
        let (bottom, top) = if self.vertical {
            (self.rise - right, self.rise - left)
        } else {
            (self.rise, self.rise + self.size)
        };
        let (a, b) = if self.vertical {
            (-self.size * 0.5, self.size * 0.5)
        } else {
            (left, right)
        };
        let (x0, y0) = matrix.apply(a, bottom);
        let (x1, y1) = matrix.apply(b, bottom);
        let (x2, y2) = matrix.apply(a, top);
        let (x3, y3) = matrix.apply(b, top);
        Rect::new(
            x0.min(x1).min(x2).min(x3),
            y0.min(y1).min(y2).min(y3),
            x0.max(x1).max(x2).max(x3),
            y0.max(y1).max(y2).max(y3),
        )
    }

    fn bounds(&self) -> Rect {
        let matrix = self.matrix;
        // A font that reports no advances leaves the pen where it started; half an
        // em per character is the estimate the built-in alphabet uses, and it is
        // stated here rather than hidden in a caller.
        let advance = if self.advance > 0.0 {
            self.advance
        } else {
            self.size * 0.5 * self.text.chars().count() as f64 * self.horizontal_scale
        };
        let (bottom, top) = if self.vertical {
            (self.rise - advance, self.rise)
        } else {
            (self.rise, self.rise + self.size)
        };
        let (a, b) = if self.vertical {
            (-self.size * 0.5, self.size * 0.5)
        } else {
            (0.0, advance)
        };
        let (x0, y0) = matrix.apply(a, bottom);
        let (x1, y1) = matrix.apply(b, bottom);
        let (x2, y2) = matrix.apply(a, top);
        let (x3, y3) = matrix.apply(b, top);
        Rect::new(
            x0.min(x1).min(x2).min(x3),
            y0.min(y1).min(y2).min(y3),
            x0.max(x1).max(x2).max(x3),
            y0.max(y1).max(y2).max(y3),
        )
    }
}

impl Document {
    /// Extract the text of a page's content streams.
    pub fn extract_text(&self, page: &Page) -> Result<String> {
        let content = self.page_content(page)?;
        self.extract_text_from(&content, page.resources.as_ref())
    }

    /// Extract text from a decoded content stream and its resource dictionary.
    pub fn extract_text_from(
        &self,
        content: &[u8],
        resources: Option<&Dictionary>,
    ) -> Result<String> {
        let mut lines = TextInterpreter::new(self, resources).run(content)?;
        if lines.len() == 1 {
            return Ok(lines.remove(0).text);
        }
        let capacity = lines
            .iter()
            .map(|line| line.text.len())
            .sum::<usize>()
            .saturating_add(lines.len().saturating_sub(1));
        let mut out = String::with_capacity(capacity);
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(&line.text);
        }
        Ok(out)
    }

    /// The page's lines with their rectangles, in the same order `extract_text`
    /// reports the text ([ADR 0008](../docs/adr/0008-positioned-text.md)).
    pub fn spans(&self, page: &Page) -> Result<Vec<TextSpan>> {
        let content = self.page_content(page)?;
        self.spans_from(&content, page.resources.as_ref())
    }

    /// Every occurrence of `needle` in the document's pages, case-insensitively.
    ///
    /// The search runs over the **spans**, so a phrase is found inside a line and
    /// never across a line break: a reader searching "first line" wants the words,
    /// and a reader searching for text that only matches if two lines are glued
    /// together wants a different tool. An empty needle matches nothing rather than
    /// everything.
    pub fn search(&self, needle: &str) -> Result<Vec<PageHits>> {
        let folded = needle.to_lowercase();
        let mut found = Vec::new();
        if folded.is_empty() {
            return Ok(found);
        }
        self.with_pages(|pages| -> Result<()> {
            for (index, page) in pages.iter().enumerate() {
                let content = self.page_content(page)?;
                let mut hits = Vec::new();
                // A hit needs its own rectangle, which is cut from the characters'
                // advances -- so this path asks the interpreter to keep them.
                for span in self.spans_with_positions(&content, page.resources.as_ref())? {
                    let (haystack, origin) = fold_with_origin(&span.text);
                    let mut from = 0;
                    while let Some(at) = haystack[from..].find(&folded) {
                        let start = from + at;
                        let end = start + folded.len();
                        // The matched slice of the *original* text, which keeps its case.
                        let first = origin[start];
                        let last = origin[end - 1] + 1;
                        let text = span.text.chars().skip(first).take(last - first).collect();
                        hits.push(SearchHit {
                            text,
                            bounds: span.bounds,
                        });
                        from = end;
                    }
                }
                if !hits.is_empty() {
                    found.push(PageHits { page: index, hits });
                }
            }
            Ok(())
        })??;
        Ok(found)
    }

    /// The spans of a decoded content stream, with each character's advance kept
    /// for the line -- what a hit's own rectangle is cut from.
    pub(crate) fn spans_with_positions(
        &self,
        content: &[u8],
        resources: Option<&Dictionary>,
    ) -> Result<Vec<TextSpan>> {
        let lines = TextInterpreter::new(self, resources)
            .with_positions()
            .run(content)?;
        let mut spans = Vec::with_capacity(lines.len());
        for line in lines {
            spans.push(TextSpan {
                bounds: line.bounds(),
                text: line.text,
            });
        }
        Ok(spans)
    }

    /// Every match of `needle`, with the rectangle of the matched characters.
    ///
    /// The match is found on the lowercased line, as [`Document::search`] finds it,
    /// but the offsets and the rectangle describe the *original* text: folding can
    /// change length (`İ` lowercases to two code points), so the folded string is
    /// built with a map back to the characters it came from.
    pub fn search_matches(&self, needle: &str) -> Result<Vec<PageMatches>> {
        let folded_needle = needle.to_lowercase();
        let mut found = Vec::new();
        if folded_needle.is_empty() {
            return Ok(found);
        }
        self.with_pages(|pages| -> Result<()> {
            for (index, page) in pages.iter().enumerate() {
                let content = self.page_content(page)?;
                let lines = TextInterpreter::new(self, page.resources.as_ref())
                    .with_positions()
                    .run(&content)?;
                let mut matches = Vec::new();
                for line in &lines {
                    let (folded, origin) = fold_with_origin(&line.text);
                    let mut from = 0;
                    while let Some(at) = folded[from..].find(&folded_needle) {
                        let start = from + at;
                        let end = start + folded_needle.len();
                        let first = origin[start];
                        let last = origin[end - 1] + 1;
                        matches.push(SearchMatch {
                            text: line.text.chars().skip(first).take(last - first).collect(),
                            line: line.bounds(),
                            bounds: line.bounds_of(first, last),
                            start: first,
                            end: last,
                        });
                        from = end;
                    }
                }
                if !matches.is_empty() {
                    found.push(PageMatches {
                        page: index,
                        matches,
                    });
                }
            }
            Ok(())
        })??;
        Ok(found)
    }

    /// Spans of a decoded content stream and its resource dictionary.
    pub fn spans_from(
        &self,
        content: &[u8],
        resources: Option<&Dictionary>,
    ) -> Result<Vec<TextSpan>> {
        let lines = TextInterpreter::new(self, resources).run(content)?;
        let mut spans = Vec::with_capacity(lines.len());
        for line in lines {
            spans.push(TextSpan {
                bounds: line.bounds(),
                text: line.text,
            });
        }
        Ok(spans)
    }
}

/// The lowercased text and, for each of its *bytes*, the character index it came
/// from in the original.
///
/// `to_lowercase` can change length (`İ` is two code points), so a byte found in
/// the folded string cannot be used as an offset into the original without a map.
fn fold_with_origin(text: &str) -> (String, Vec<usize>) {
    let mut folded = String::with_capacity(text.len());
    let mut origin = Vec::with_capacity(text.len());
    for (index, character) in text.chars().enumerate() {
        for lowered in character.to_lowercase() {
            let before = folded.len();
            folded.push(lowered);
            origin.extend(core::iter::repeat_n(index, folded.len() - before));
        }
    }
    (folded, origin)
}

/// The byte offset of a character position in `text`.
fn char_to_byte(text: &str, characters: usize) -> usize {
    text.char_indices()
        .nth(characters)
        .map_or(text.len(), |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::find_operator;

    #[test]
    fn inline_image_terminator_must_be_a_whole_operator() {
        assert_eq!(find_operator(b"abc EI more", b"EI"), Some(4));
        assert_eq!(find_operator(b"EI", b"EI"), Some(0));
        assert_eq!(
            find_operator(b"tailEIx", b"EI"),
            None,
            "EI inside a word is not the operator"
        );
        assert_eq!(find_operator(b"no terminator", b"EI"), None);
    }
}

#[cfg(test)]
mod width_tests;
