//! Composite-font code maps: splitting content bytes by a CMap code space and
//! producing text and advances for extraction.

use alloc::vec::Vec;

use super::font_mapping::RecoveredMap;
use crate::cmap::{Predefined, ToUnicode};
use crate::cmap_encoding::EncodingCMap;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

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
        let wmode = document
            .resolve_shallow(Some(wmode))?
            .unwrap_or(Object::Null);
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
    match document.resolve_shallow(item)?.unwrap_or(Object::Null) {
        Object::Integer(value) => Ok(value as f64),
        Object::Real(value) => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

fn metric_integer(document: &Document, item: Option<&Object>, what: &'static str) -> Result<i64> {
    match document.resolve_shallow(item)?.unwrap_or(Object::Null) {
        Object::Integer(value) => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

#[path = "content_cmap_decode.rs"]
mod decode;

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
        /// CID → text recovered from the ordering or embedded font program.
        recovered: Option<RecoveredMap>,
    },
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
