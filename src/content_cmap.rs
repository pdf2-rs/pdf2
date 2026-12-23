//! Composite-font code maps: splitting content bytes by a CMap code space and
//! producing text and advances for extraction.

use alloc::string::String;
use alloc::vec::Vec;

use super::Widths;
use crate::cmap::{Predefined, ToUnicode};
use crate::cmap_encoding::EncodingCMap;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Resolve a font encoding's `/Differences` array and apply it.
///
/// The entry ceiling is checked before `Document::resolve` descends into a
/// direct array: resolving clones every referenced object, so an oversized
/// crafted array must be refused before it pays for its entries.
pub(super) fn apply_encoding_differences(
    document: &Document,
    encoding: &mut crate::encoding::Encoding,
    value: &Object,
) -> Result<()> {
    if let Object::Array(items) = value
        && items.len() > 4096
    {
        return Err(Error::TooMany {
            what: "/Differences entries",
            limit: 4096,
        });
    }
    let resolved = document.resolve(Some(value))?.unwrap_or(Object::Null);
    let Object::Array(items) = resolved else {
        return Err(Error::Malformed {
            what: "/Differences must be an array",
            offset: None,
        });
    };
    encoding.apply_differences(&items)
}

/// A CID's vertical displacement, from `/W2` with `/DW2` as the default (9.7.4.3).
///
/// `/DW2` is `[v1y w1y]`; only the displacement component `w1y` moves the pen.
/// Its spec default is `[880 -1000]`, so a glyph without an explicit metric
/// advances one em down the page.
#[derive(Debug, Clone)]
pub(super) struct VerticalMetrics {
    /// `/DW2`'s `w1y`, in thousandths of an em.
    default: f64,
    /// `/W2` runs: first CID, last CID, and each CID's `w1y` in thousandths.
    runs: Vec<(u32, u32, Vec<f64>)>,
}

impl Default for VerticalMetrics {
    fn default() -> Self {
        Self {
            default: -1000.0,
            runs: Vec::new(),
        }
    }
}

impl VerticalMetrics {
    /// The displacement `w1y` for `cid`, in thousandths of an em.
    fn displacement(&self, cid: u32) -> f64 {
        let index = self.runs.partition_point(|(first, _, _)| *first <= cid);
        let Some((first, last, values)) = index.checked_sub(1).map(|pos| &self.runs[pos]) else {
            return self.default;
        };
        if cid > *last {
            return self.default;
        }
        if values.len() == 1 {
            return values[0];
        }
        let offset = usize::try_from(cid - first).unwrap_or(usize::MAX);
        values.get(offset).copied().unwrap_or(self.default)
    }

    /// Whether the descendant CIDFont carries `/WMode 1` (the renderer honours
    /// this alongside the CMap's writing mode for writers that put it there).
    pub(super) fn descendant_vertical(
        document: &Document,
        descendant: &Dictionary,
    ) -> Result<bool> {
        let Some(wmode) = descendant.get(b"WMode") else {
            return Ok(false);
        };
        let wmode = document.resolve(Some(wmode))?.unwrap_or(Object::Null);
        Ok(matches!(wmode, Object::Integer(1)))
    }

    /// Read `/DW2` and `/W2` from a CIDFont dictionary.
    pub(super) fn parse(document: &Document, descendant: &Dictionary) -> Result<Self> {
        let mut metrics = Self::default();
        if let Some(dw2) = descendant.get(b"DW2") {
            let resolved;
            let items: &[Object] = match dw2 {
                Object::Array(items) => items.as_slice(),
                other => {
                    resolved = document.resolve(Some(other))?.unwrap_or(Object::Null);
                    let Object::Array(items) = &resolved else {
                        return Err(Error::malformed("/DW2 must be an array"));
                    };
                    items.as_slice()
                }
            };
            if items.len() != 2 {
                return Err(Error::malformed("/DW2 must be two numbers"));
            }
            let _v1y = metric_number(document, items.first(), "/DW2 must be two numbers")?;
            metrics.default = metric_number(document, items.get(1), "/DW2 must be two numbers")?;
        }
        let Some(w2) = descendant.get(b"W2") else {
            return Ok(metrics);
        };
        let resolved;
        let items: &[Object] = match w2 {
            Object::Array(items) => items.as_slice(),
            other => {
                resolved = document.resolve(Some(other))?.unwrap_or(Object::Null);
                let Object::Array(items) = &resolved else {
                    return Err(Error::malformed("/W2 must be an array"));
                };
                items.as_slice()
            }
        };
        let mut index = 0;
        while index < items.len() {
            let first = u32::try_from(metric_integer(
                document,
                items.get(index),
                "/W2 entries start with a CID",
            )?)
            .map_err(|_| Error::malformed("/W2 CIDs must not be negative"))?;
            match items.get(index + 1) {
                Some(item) => {
                    let resolved;
                    let next: &Object = match item {
                        Object::Array(_) => item,
                        _ => {
                            resolved = document.resolve(Some(item))?.unwrap_or(Object::Null);
                            &resolved
                        }
                    };
                    match next {
                        Object::Array(list) => {
                            if list.len() % 3 != 0 {
                                return Err(Error::malformed(
                                    "/W2 array entries are groups of three",
                                ));
                            }
                            let mut run = Vec::with_capacity(list.len() / 3);
                            for group in list.as_chunks::<3>().0 {
                                let w1y = metric_number(
                                    document,
                                    group.first(),
                                    "/W2 metrics must be numbers",
                                )?;
                                let _v1x = metric_number(
                                    document,
                                    group.get(1),
                                    "/W2 metrics must be numbers",
                                )?;
                                let _v1y = metric_number(
                                    document,
                                    group.get(2),
                                    "/W2 metrics must be numbers",
                                )?;
                                run.push(w1y);
                            }
                            if !run.is_empty() {
                                let last = first.saturating_add(
                                    u32::try_from(run.len() - 1).unwrap_or(u32::MAX),
                                );
                                metrics.runs.push((first, last, run));
                            }
                            index += 2;
                        }
                        Object::Integer(last) => {
                            let last = u32::try_from(*last)
                                .map_err(|_| Error::malformed("/W2 CIDs must not be negative"))?;
                            let w1y = metric_number(
                                document,
                                items.get(index + 2),
                                "/W2 range needs three metrics",
                            )?;
                            let _v1x = metric_number(
                                document,
                                items.get(index + 3),
                                "/W2 range needs three metrics",
                            )?;
                            let _v1y = metric_number(
                                document,
                                items.get(index + 4),
                                "/W2 range needs three metrics",
                            )?;
                            metrics.runs.push((first, last, alloc::vec![w1y]));
                            index += 5;
                        }
                        _ => {
                            return Err(Error::malformed(
                                "/W2 entry is neither an array nor a range",
                            ));
                        }
                    }
                }
                None => return Err(Error::malformed("/W2 entries start with a CID")),
            }
        }
        metrics.runs.sort_by_key(|(first, ..)| *first);
        Ok(metrics)
    }
}

fn metric_number(document: &Document, item: Option<&Object>, what: &'static str) -> Result<f64> {
    let Some(item) = item else {
        return Err(Error::malformed(what));
    };
    let item = document.resolve(Some(item))?.unwrap_or(Object::Null);
    match item {
        Object::Integer(value) => Ok(value as f64),
        Object::Real(value) => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

fn metric_integer(document: &Document, item: Option<&Object>, what: &'static str) -> Result<i64> {
    let Some(item) = item else {
        return Err(Error::malformed(what));
    };
    let item = document.resolve(Some(item))?.unwrap_or(Object::Null);
    match item {
        Object::Integer(value) => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

/// How a composite font's codes become text.
#[derive(Debug, Clone)]
pub(super) enum CodeMap {
    /// The page's `/ToUnicode` CMap.
    ToUnicode(ToUnicode),
    /// A predefined CMap shipped as data (`/90ms-RKSJ-H` and friends).
    Predefined(Predefined),
    /// An embedded `/Encoding` CMap stream, with an optional `/ToUnicode` map
    /// for the text and the CMap's `usecmap` table as the fallback.
    Encoding {
        /// The parsed encoding CMap: code space and code -> CID (boxed so simple
        /// fonts do not pay its size in every cached Font).
        cmap: alloc::boxed::Box<EncodingCMap>,
        /// The `/ToUnicode` map, when the font carries one.
        to_unicode: Option<ToUnicode>,
    },
}

impl CodeMap {
    /// Append the text `code` maps to, returning whether it mapped at all.
    ///
    /// `ToUnicode::text` borrows its mapping and a predefined CMap yields one
    /// `char`, so the old `Option<String>` return allocated once per glyph;
    /// extraction pushes straight into the run's `String` instead.
    fn append_text(&self, code: u32, length: u8, out: &mut String) -> bool {
        match self {
            Self::ToUnicode(map) => {
                if let Some(text) = map.text(code, length) {
                    out.push_str(text);
                    true
                } else {
                    false
                }
            }
            Self::Predefined(map) => {
                if let Some(text) = map.text(code, length) {
                    out.push(text);
                    true
                } else {
                    false
                }
            }
            Self::Encoding { cmap, to_unicode } => {
                if let Some(map) = to_unicode
                    && let Some(text) = map.text(code, length)
                {
                    out.push_str(text);
                    return true;
                }
                if let Some(text) = cmap.text(code, length) {
                    out.push(text);
                    return true;
                }
                false
            }
        }
    }

    fn code_lengths(&self) -> &[u8] {
        match self {
            Self::ToUnicode(map) => map.code_lengths(),
            Self::Predefined(map) => map.code_lengths(),
            Self::Encoding { cmap, .. } => cmap.code_lengths(),
        }
    }

    fn narrowest(&self) -> usize {
        self.code_lengths()
            .first()
            .copied()
            .map_or(1, usize::from)
            .max(1)
    }

    /// Consume one code from `bytes[position..]`, returning the code, its width
    /// and the next position, or `None` when nothing at that position maps.
    fn next_code(&self, bytes: &[u8], position: usize) -> Option<(u32, u8, usize)> {
        match self {
            Self::ToUnicode(map) => legacy_next(
                bytes,
                position,
                map.code_lengths(),
                map.max_code_length(),
                |code, length| map.text(code, length).is_some(),
            ),
            Self::Predefined(map) => legacy_next(
                bytes,
                position,
                map.code_lengths(),
                map.max_code_length(),
                |code, length| map.text(code, length).is_some(),
            ),
            Self::Encoding { cmap, .. } => cmap.code_at(bytes, position),
        }
    }

    /// The code's advance in em: the CID's `/W` width for an encoding CMap, and
    /// the code's width for the Identity/predefined paths as before.
    fn advance_em(&self, code: u32, length: u8, widths: &Widths) -> f64 {
        match self {
            Self::ToUnicode(_) | Self::Predefined(_) => widths.width(code) / 1000.0,
            Self::Encoding { cmap, .. } => {
                let cid = cmap.cid(code, length).unwrap_or(0);
                widths.width(cid) / 1000.0
            }
        }
    }

    /// The text `bytes` stand for, with each piece's character count and advance.
    pub(super) fn pieces(
        &self,
        bytes: &[u8],
        widths: &Widths,
    ) -> (String, Vec<(usize, f64, bool)>) {
        let narrowest = self.narrowest();
        let estimated_codes = bytes.len() / narrowest + 1;
        let mut text = String::with_capacity(bytes.len());
        let mut pieces = Vec::with_capacity(estimated_codes);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            let before = text.len();
            self.append_text(code, length, &mut text);
            let characters = text[before..].chars().count();
            let word = length == 1 && code == 32;
            pieces.push((characters, self.advance_em(code, length, widths), word));
            position = next;
        }
        (text, pieces)
    }

    /// The code's vertical displacement in em from `/W2`/`/DW2`, keyed by CID.
    fn vertical_advance_em(&self, code: u32, length: u8, vertical: &VerticalMetrics) -> f64 {
        let cid = match self {
            Self::ToUnicode(_) | Self::Predefined(_) => code,
            Self::Encoding { cmap, .. } => cmap.cid(code, length).unwrap_or(0),
        };
        vertical.displacement(cid) / 1000.0
    }

    /// The text `bytes` stand for in vertical writing, with each piece's
    /// character count, vertical displacement in em, and word-spacing flag.
    pub(super) fn vertical_pieces(
        &self,
        bytes: &[u8],
        vertical: &VerticalMetrics,
    ) -> (String, Vec<(usize, f64, bool)>) {
        let narrowest = self.narrowest();
        let estimated_codes = bytes.len() / narrowest + 1;
        let mut text = String::with_capacity(bytes.len());
        let mut pieces = Vec::with_capacity(estimated_codes);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            let before = text.len();
            self.append_text(code, length, &mut text);
            let characters = text[before..].chars().count();
            let word = length == 1 && code == 32;
            pieces.push((
                characters,
                self.vertical_advance_em(code, length, vertical),
                word,
            ));
            position = next;
        }
        (text, pieces)
    }

    /// The text `bytes` stand for in vertical writing, the sum of its vertical
    /// displacements in em, and the code/word-space counts.
    pub(super) fn vertical_decode(
        &self,
        bytes: &[u8],
        vertical: &VerticalMetrics,
    ) -> (String, f64, usize, usize) {
        let narrowest = self.narrowest();
        let mut text = String::with_capacity(bytes.len());
        let (mut advance, mut codes, mut spaces) = (0.0, 0, 0);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            self.append_text(code, length, &mut text);
            advance += self.vertical_advance_em(code, length, vertical);
            codes += 1;
            if length == 1 && code == 32 {
                spaces += 1;
            }
            position = next;
        }
        (text, advance, codes, spaces)
    }

    /// The text `bytes` stand for, the sum of its advances in em, and the code/space counts.
    pub(super) fn decode(&self, bytes: &[u8], widths: &Widths) -> (String, f64, usize, usize) {
        let narrowest = self.narrowest();
        let mut text = String::with_capacity(bytes.len());
        let (mut advance, mut codes, mut spaces) = (0.0, 0, 0);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            self.append_text(code, length, &mut text);
            advance += self.advance_em(code, length, widths);
            codes += 1;
            if length == 1 && code == 32 {
                spaces += 1;
            }
            position = next;
        }
        (text, advance, codes, spaces)
    }
}

/// The original composite-font splitter: one declared width consumes directly,
/// a variable code space tries the widest code whose mapping exists.
fn legacy_next(
    bytes: &[u8],
    position: usize,
    lengths: &[u8],
    max_code_length: u8,
    maps: impl Fn(u32, u8) -> bool,
) -> Option<(u32, u8, usize)> {
    let narrowest = lengths.first().map_or(1, |length| usize::from(*length));
    let mut width = if lengths.len() == 1 {
        narrowest
    } else {
        usize::from(max_code_length)
    };
    while width >= narrowest {
        if position + width <= bytes.len() {
            let code = super::pack(&bytes[position..position + width]);
            let length = u8::try_from(width).unwrap_or(2);
            let matched = lengths.len() == 1 || maps(code, length);
            if matched {
                return Some((code, length, position + width));
            }
        }
        if width == narrowest {
            break;
        }
        width -= 1;
    }
    None
}
