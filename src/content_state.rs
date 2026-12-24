//! Saved graphics state (`q`/`Q`) and marked-content property lookup.

use super::{Font, LINE_TOLERANCE, Line, Matrix, TextInterpreter, difference};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

/// Pages with fewer lines than this scan linearly; the index is built when the
/// page crosses the threshold, so a one-line page pays no extra allocation.
const MIN_INDEX_LINES: usize = 8;

/// Ceiling on an array where a marked-content property dictionary or text
/// string is expected: resolving a direct array follows every reference, so an
/// oversized crafted array must be refused before expansion.
const MAX_PROPERTY_ARRAY_ENTRIES: usize = 4096;

/// A sorted coordinate index over the lines already placed on a page.
///
/// Horizontal lines are keyed by `-y` (documents paint top-down, so appends
/// dominate) and vertical lines by `x`; keys are ordered with `total_cmp` so a
/// lookup is a binary search and a match is still the earliest inserted line
/// within [`super::LINE_TOLERANCE`].
pub(super) struct LineIndex {
    horizontal: Vec<(f64, usize)>,
    vertical: Vec<(f64, usize)>,
}

impl LineIndex {
    pub(super) fn new() -> Self {
        Self {
            horizontal: Vec::new(),
            vertical: Vec::new(),
        }
    }

    pub(super) fn matches(line: &Line, vertical: bool, x: f64, y: f64, space: u32) -> bool {
        line.vertical == vertical
            && line.space == space
            && if vertical {
                difference(line.x, x) <= LINE_TOLERANCE
            } else {
                difference(line.y, y) <= LINE_TOLERANCE
            }
    }

    pub(super) fn insert(
        &mut self,
        lines: &[Line],
        line: usize,
        x: f64,
        y: f64,
        vertical: bool,
        space: u32,
    ) {
        if lines.len() < MIN_INDEX_LINES {
            return;
        }
        if lines.len() == MIN_INDEX_LINES {
            for (index, existing) in lines.iter().enumerate() {
                self.push(
                    index,
                    existing.x,
                    existing.y,
                    existing.vertical,
                    existing.space,
                );
            }
            return;
        }
        self.push(line, x, y, vertical, space);
    }

    fn push(&mut self, line: usize, x: f64, y: f64, vertical: bool, space: u32) {
        let (entries, key) = if vertical {
            (&mut self.vertical, x)
        } else {
            (&mut self.horizontal, -y)
        };
        let at = entries.partition_point(|&(value, _)| value.total_cmp(&key).is_lt());
        entries.insert(at, (key, line));
        let _ = space;
    }

    pub(super) fn find(
        &self,
        lines: &[Line],
        vertical: bool,
        x: f64,
        y: f64,
        space: u32,
    ) -> Option<usize> {
        if lines.len() < MIN_INDEX_LINES {
            return lines
                .iter()
                .position(|line| Self::matches(line, vertical, x, y, space));
        }
        let (entries, key) = if vertical {
            (&self.vertical, x)
        } else {
            (&self.horizontal, -y)
        };
        // A slightly wider window guarantees a boundary value whose rounded
        // `key + tolerance` lands one ulp inside still reaches the exact check.
        let window = LINE_TOLERANCE * 2.0;
        let low = key - window;
        let high = key + window;
        let start = entries.partition_point(|&(value, _)| value.total_cmp(&low).is_lt());
        let mut found: Option<usize> = None;
        for &(value, line) in &entries[start..] {
            if value.total_cmp(&high).is_gt() {
                break;
            }
            let Some(existing) = lines.get(line) else {
                continue;
            };
            if Self::matches(existing, vertical, x, y, space) {
                found = Some(match found {
                    Some(best) if best <= line => best,
                    _ => line,
                });
            }
        }
        found
    }
}

fn property_array_limit() -> Error {
    Error::TooMany {
        what: "a marked-content property array",
        limit: MAX_PROPERTY_ARRAY_ENTRIES,
    }
}

/// The graphics state `q` saves and `Q` restores for text extraction.
pub(super) struct Saved {
    ctm: Matrix,
    char_spacing: f64,
    word_spacing: f64,
    horizontal_scale: f64,
    rise: f64,
    leading: f64,
    size: f64,
    font: Option<Arc<Font>>,
    vertical: bool,
    pen_tracked: bool,
    /// The text and text line matrices are pushed and popped by `q`/`Q` inside
    /// a text object (9.4.1, ISO 32000-2:2020).
    text_matrix: Matrix,
    line_x: f64,
    line_y: f64,
    pen_x: f64,
    pen_y: f64,
    pen_positioned: bool,
}

impl TextInterpreter<'_> {
    pub(super) fn save_state(&mut self) {
        self.ctm_stack.push(Saved {
            ctm: self.ctm,
            char_spacing: self.char_spacing,
            word_spacing: self.word_spacing,
            horizontal_scale: self.horizontal_scale,
            rise: self.rise,
            leading: self.leading,
            size: self.size,
            font: self.font.clone(),
            vertical: self.vertical,
            pen_tracked: self.pen_tracked,
            text_matrix: self.text_matrix,
            line_x: self.line_x,
            line_y: self.line_y,
            pen_x: self.pen_x,
            pen_y: self.pen_y,
            pen_positioned: self.pen_positioned,
        });
    }

    pub(super) fn restore_state(&mut self) {
        let Some(saved) = self.ctm_stack.pop() else {
            return;
        };
        self.ctm = saved.ctm;
        self.char_spacing = saved.char_spacing;
        self.word_spacing = saved.word_spacing;
        self.horizontal_scale = saved.horizontal_scale;
        self.rise = saved.rise;
        self.leading = saved.leading;
        self.size = saved.size;
        self.font = saved.font;
        self.vertical = saved.vertical;
        self.pen_tracked = saved.pen_tracked;
        self.text_matrix = saved.text_matrix;
        self.line_x = saved.line_x;
        self.line_y = saved.line_y;
        self.pen_x = saved.pen_x;
        self.pen_y = saved.pen_y;
        self.pen_positioned = saved.pen_positioned;
    }

    fn resolve_property_dict(&self, value: &Object) -> Result<Option<Dictionary>> {
        match value {
            Object::Dictionary(dict) => Ok(Some(dict.clone())),
            Object::Reference(id) => match self.document.get_object(*id)? {
                Object::Dictionary(dict) => Ok(Some(dict)),
                Object::Array(items) if items.len() > MAX_PROPERTY_ARRAY_ENTRIES => {
                    Err(property_array_limit())
                }
                _ => Ok(None),
            },
            Object::Array(items) if items.len() > MAX_PROPERTY_ARRAY_ENTRIES => {
                Err(property_array_limit())
            }
            _ => Ok(None),
        }
    }

    /// Resolve a `/BDC` `/ActualText` value to its text, without resolving a
    /// direct array (which must be treated as malformed rather than expanded).
    /// The string is capped before and after decoding like every other text
    /// read, so a single marked-content operator cannot carry an oversized
    /// replacement string into extraction output.
    pub(super) fn resolve_actual_text(&self, value: &Object) -> Result<Option<String>> {
        match value {
            Object::String(string) => Ok(Some(crate::caps::text(string)?)),
            Object::Reference(id) => match self.document.get_object(*id)? {
                Object::String(string) => Ok(Some(crate::caps::text(&string)?)),
                _ => Ok(None),
            },
            Object::Array(items) if items.len() > MAX_PROPERTY_ARRAY_ENTRIES => {
                Err(property_array_limit())
            }
            _ => Ok(None),
        }
    }

    /// Resolve a `BDC` property operand: a dictionary/reference directly, or a
    /// name in the resource dictionary's `/Properties` subdictionary (§14.6.1).
    pub(super) fn marked_properties(&self, properties: &Object) -> Result<Option<Dictionary>> {
        let value = if let Object::Name(name) = properties {
            let Some(resources) = self.resources.as_deref() else {
                return Ok(None);
            };
            let Some(properties) = resources.get(b"Properties") else {
                return Ok(None);
            };
            let Some(list) = self.resolve_property_dict(properties)? else {
                return Ok(None);
            };
            let Some(entry) = list.get(name) else {
                return Ok(None);
            };
            entry.clone()
        } else {
            properties.clone()
        };
        self.resolve_property_dict(&value)
    }
}
