//! Composite (Type 0) CID fonts: encoding CMaps, widths and glyph ids.

use std::borrow::Cow;
use std::rc::Rc;

use pdf2::{Dictionary, Document, Encoding, Object};

use crate::Error;
use crate::cid_encoding::CidEncoding;
use crate::font::Font;
use crate::font_hot::EmbeddedKind;
use crate::image::resolve;

/// Most top-level entries a `/W` or `/W2` array may hold.
const MAX_WIDTH_ENTRIES: usize = 4096;
/// Most width values one CID font may retain across all runs.
const MAX_WIDTH_VALUES: usize = 65_536;
/// Most entries a `/CIDToGIDMap` stream may map (the 16-bit CID space).
const MAX_CID_TO_GID_ENTRIES: usize = 65_536;

/// Why a Type 0 font could not be loaded.
pub(crate) enum LoadError {
    /// The font family is not one the renderer can draw; noted on the page.
    Note(&'static str),
    /// A crafted dictionary shape exceeded a bound; aborts the page render.
    Fatal(Error),
}

impl From<Error> for LoadError {
    fn from(error: Error) -> Self {
        Self::Fatal(error)
    }
}

/// A composite (Type 0) font: codes split by its CMap, CIDs mapped to glyph ids,
/// `/W`/`/DW` widths and the writing mode (9.7.4).
#[derive(Debug, Clone)]
pub(crate) struct CidFont {
    pub(crate) font: Rc<Font>,
    to_gid: CidToGid,
    widths: CidWidths,
    /// `/W2`/`/DW2` vertical displacements (`9.7.4.3`), in thousandths of an em.
    vertical_widths: VerticalWidths,
    /// `/WMode 1`: the font writes vertically, so the pen advances down the page
    /// by each glyph's advance rather than across it (9.7.4.2).
    pub(crate) vertical: bool,
    /// `None` for the Identity-H/V fast path; otherwise the code → CID CMap.
    pub(crate) encoding: Option<Rc<CidEncoding>>,
}

#[derive(Debug, Clone)]
enum CidToGid {
    Identity,
    Table(Vec<u16>),
}

#[derive(Debug, Clone, Default)]
struct CidWidths {
    /// `/W` runs `(first, last, widths)`, in 1/1000 em; a range holds one width.
    ranges: Vec<(u32, u32, Vec<f64>)>,
    /// `/DW`, which the standard sets to 1000 when absent.
    default: f64,
}

/// Look up a CID in runs sorted by their first CID, as in `content_cid`.
fn range_value(ranges: &[(u32, u32, Vec<f64>)], default: f64, cid: u32) -> f64 {
    let index = ranges.partition_point(|(first, _, _)| *first <= cid);
    let Some((first, last, widths)) = index.checked_sub(1).map(|pos| &ranges[pos]) else {
        return default;
    };
    if cid > *last {
        return default;
    }
    if widths.len() == 1 {
        return widths[0];
    }
    let offset = usize::try_from(cid - *first).unwrap_or(usize::MAX);
    widths.get(offset).copied().unwrap_or(default)
}

impl CidFont {
    /// The glyph id a CID selects through `/CIDToGIDMap`.
    pub(crate) fn glyph_id(&self, cid: u32) -> u16 {
        match &self.to_gid {
            CidToGid::Identity => u16::try_from(cid).unwrap_or(0),
            CidToGid::Table(table) => usize::try_from(cid)
                .ok()
                .and_then(|index| table.get(index))
                .copied()
                .unwrap_or(0),
        }
    }

    /// The CID's vertical displacement in em (positive down) from `/W2`/`/DW2`.
    pub(crate) fn vertical_advance(&self, cid: u32) -> f64 {
        -self.vertical_widths.displacement(cid) / 1000.0
    }

    /// The CID's advance in em from `/W`, falling back to `/DW`.
    pub(crate) fn advance(&self, cid: u32) -> f64 {
        range_value(&self.widths.ranges, self.widths.default, cid) / 1000.0
    }
}

/// Load a Type 0 font: Identity encoding or an embedded CMap stream, its
/// descendant CIDFontType2/CIDFontType0 program, `/W` widths and writing mode.
pub(crate) fn load(document: &Document, font: &Dictionary) -> Result<CidFont, LoadError> {
    let (encoding, identity_vertical) =
        crate::cid_encoding::load(document, font).map_err(LoadError::Note)?;
    let descendant = match resolve(document, font.get(b"DescendantFonts")) {
        Ok(Object::Array(items)) => items
            .first()
            .and_then(|item| resolve(document, Some(item)).ok()),
        _ => None,
    };
    let Some(Object::Dictionary(descendant)) = descendant else {
        return Err(LoadError::Note("font:Type0-descendant"));
    };
    let subtype = match resolve(document, descendant.get(b"Subtype")) {
        Ok(Object::Name(name)) => name,
        _ => Vec::new(),
    };
    // CIDFontType2 is TrueType, CIDFontType0 is CFF; both draw once the
    // program is wrapped, so the only difference here is which descriptor
    // entry carries it.
    if subtype != b"CIDFontType2" && subtype != b"CIDFontType0" {
        return Err(LoadError::Note("font:CIDFontType0-unknown"));
    }
    let is_cff = subtype == b"CIDFontType0";
    let program = descendant
        .get(b"FontDescriptor")
        .and_then(|descriptor| resolve(document, Some(descriptor)).ok())
        .and_then(|descriptor| match descriptor {
            Object::Dictionary(descriptor) => {
                let entries: &[&[u8]] = if is_cff {
                    &[b"FontFile3"]
                } else {
                    &[b"FontFile2", b"FontFile3"]
                };
                entries.iter().find_map(|entry| {
                    let Object::Reference(id) = descriptor.get(entry)? else {
                        return None;
                    };
                    let data = document.stream_data(*id).ok()?;
                    crate::font_hot::embedded_font(
                        EmbeddedKind::OpenType,
                        &Encoding::standard(),
                        data,
                        false,
                    )
                })
            }
            _ => None,
        });
    let Some(program) = program else {
        return Err(LoadError::Note("font:Type0-no-program"));
    };
    // Read the entry unresolved: resolving it would dereference the stream
    // reference and lose the id the bytes are behind.
    let to_gid = cid_to_gid(document, &descendant)?;
    let descendant_wmode = resolve(document, descendant.get(b"WMode"))
        .ok()
        .and_then(|value| value.as_integer())
        .unwrap_or(0)
        == 1;
    let vertical = descendant_wmode
        || identity_vertical
        || encoding.as_ref().is_some_and(|cmap| cmap.vertical());
    Ok(CidFont {
        font: program,
        to_gid,
        widths: cid_widths(document, &descendant)?,
        vertical_widths: vertical_widths(document, &descendant)?,
        vertical,
        encoding,
    })
}

/// Read `/CIDToGIDMap` without retaining more entries than the table cap.
fn cid_to_gid(document: &Document, descendant: &Dictionary) -> crate::Result<CidToGid> {
    match descendant.get(b"CIDToGIDMap") {
        Some(Object::Name(name)) if name == b"Identity" => Ok(CidToGid::Identity),
        Some(Object::Reference(id)) => {
            let Ok(data) = document.stream_data(*id) else {
                return Ok(CidToGid::Identity);
            };
            let entries = data.len() / 2;
            if entries > MAX_CID_TO_GID_ENTRIES {
                return Err(Error::TooMany {
                    what: "/CIDToGIDMap entries",
                    limit: MAX_CID_TO_GID_ENTRIES,
                });
            }
            Ok(CidToGid::Table(
                data.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_be_bytes(*pair))
                    .collect(),
            ))
        }
        // Absent means identity.
        _ => Ok(CidToGid::Identity),
    }
}

/// `/W2` runs and `/DW2` from a CID font dictionary (`9.7.4.3`). `/DW2` is
/// `[v1y w1y]` with the spec default `[880 -1000]`, and `/W2` entries carry
/// `(w1y, v1x, v1y)`; only `w1y` moves the pen.
#[derive(Debug, Clone)]
struct VerticalWidths {
    default: f64,
    ranges: Vec<(u32, u32, Vec<f64>)>,
}

impl Default for VerticalWidths {
    fn default() -> Self {
        Self {
            default: -1000.0,
            ranges: Vec::new(),
        }
    }
}

impl VerticalWidths {
    fn displacement(&self, cid: u32) -> f64 {
        range_value(&self.ranges, self.default, cid)
    }
}

fn vertical_widths(document: &Document, descendant: &Dictionary) -> crate::Result<VerticalWidths> {
    let mut metrics = VerticalWidths::default();
    if let Some(dw2) = descendant.get(b"DW2") {
        let items = width_array(document, Some(dw2), "/DW2 entries")?;
        if let Some(w1y) = items.get(1) {
            let w1y = entry_number(document, Some(w1y), "/DW2 must be a number")?;
            if w1y.is_finite() {
                metrics.default = w1y;
            }
        }
    }
    let Some(w2) = descendant.get(b"W2") else {
        return Ok(metrics);
    };
    let items = width_array(document, Some(w2), "/W2 entries")?;
    let mut retained = 0usize;
    let mut index = 0;
    while index < items.len() {
        let first = entry_number(document, items.get(index), "/W2 entries must be numbers")?;
        if !first.is_finite() || first < 0.0 {
            return Err(Error::Malformed {
                what: "/W2 entries must be numbers",
                offset: None,
            });
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let start = first as u32;
        let Some(next) = items.get(index + 1) else {
            return Err(Error::Malformed {
                what: "/W2 entry is neither an array nor a range",
                offset: None,
            });
        };
        if let Some(list) = width_list(
            document,
            Some(next),
            MAX_WIDTH_VALUES - retained,
            3,
            "/W2 width values",
        )? {
            if list.len() % 3 != 0 {
                return Err(Error::Malformed {
                    what: "/W2 array entries are groups of three",
                    offset: None,
                });
            }
            let run_len = list.len() / 3;
            retain_widths(&mut retained, run_len, "/W2 width values")?;
            let mut run = Vec::with_capacity(run_len);
            for group in list.as_chunks::<3>().0 {
                let w1y = entry_number(document, group.first(), "/W2 metrics must be numbers")?;
                let _ = entry_number(document, group.get(1), "/W2 metrics must be numbers")?;
                let _ = entry_number(document, group.get(2), "/W2 metrics must be numbers")?;
                if !w1y.is_finite() {
                    return Err(Error::Malformed {
                        what: "/W2 metrics must be numbers",
                        offset: None,
                    });
                }
                run.push(w1y);
            }
            if !run.is_empty() {
                let end = start.saturating_add(u32::try_from(run.len() - 1).unwrap_or(u32::MAX));
                metrics.ranges.push((start, end, run));
            }
            index += 2;
        } else {
            let last = entry_number(document, Some(next), "/W2 entries must be numbers")?;
            let w1y = entry_number(
                document,
                items.get(index + 2),
                "/W2 entries must be numbers",
            )?;
            let _ = entry_number(
                document,
                items.get(index + 3),
                "/W2 metrics must be numbers",
            )?;
            let _ = entry_number(
                document,
                items.get(index + 4),
                "/W2 metrics must be numbers",
            )?;
            if last < 0.0 || !last.is_finite() || !w1y.is_finite() {
                return Err(Error::Malformed {
                    what: "/W2 metrics must be numbers",
                    offset: None,
                });
            }
            retain_widths(&mut retained, 1, "/W2 width values")?;
            let span = (last - first).max(0.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let end = start.saturating_add(span as u32);
            metrics.ranges.push((start, end, vec![w1y]));
            index += 5;
        }
    }
    metrics.ranges.sort_by_key(|(first, ..)| *first);
    Ok(metrics)
}

/// `/W` runs and `/DW` from a CID font dictionary (9.7.4.3).
fn cid_widths(document: &Document, descendant: &Dictionary) -> crate::Result<CidWidths> {
    let mut ranges = Vec::new();
    let default = match descendant.get(b"DW") {
        Some(value) => entry_number(document, Some(value), "/DW must be a number")?,
        None => 1000.0,
    };
    let items = width_array(document, descendant.get(b"W"), "/W entries")?;
    let mut retained = 0usize;
    let mut index = 0;
    while index < items.len() {
        let first = entry_number(document, items.get(index), "/W entries must be numbers")?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let start = first as u32;
        let Some(next) = items.get(index + 1) else {
            return Err(Error::Malformed {
                what: "/W entry is neither an array nor a range",
                offset: None,
            });
        };
        if let Some(list) = width_list(
            document,
            Some(next),
            MAX_WIDTH_VALUES - retained,
            1,
            "/W width values",
        )? {
            retain_widths(&mut retained, list.len(), "/W width values")?;
            let mut widths = Vec::with_capacity(list.len());
            for item in list.iter() {
                widths.push(entry_number(
                    document,
                    Some(item),
                    "/W entries must be numbers",
                )?);
            }
            if !widths.is_empty() {
                let last =
                    start.saturating_add(u32::try_from(widths.len() - 1).unwrap_or(u32::MAX));
                ranges.push((start, last, widths));
            }
            index += 2;
        } else {
            let last = entry_number(document, Some(next), "/W entries must be numbers")?;
            let width = entry_number(document, items.get(index + 2), "/W entries must be numbers")?;
            retain_widths(&mut retained, 1, "/W width values")?;
            // Store one width across the whole run without expanding it.
            let span = (last - first).max(0.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let end = start.saturating_add(span as u32);
            ranges.push((start, end, vec![width]));
            index += 3;
        }
    }
    ranges.sort_unstable_by_key(|(first, ..)| *first);
    Ok(CidWidths { ranges, default })
}

/// Borrow a direct `/W` or `/W2` array; an indirect one is resolved once through
/// `with_object` and cloned after its entry count is bounded.
fn width_array<'a>(
    document: &Document,
    object: Option<&'a Object>,
    what: &'static str,
) -> crate::Result<Cow<'a, [Object]>> {
    match object {
        None => Ok(Cow::Borrowed(&[])),
        Some(Object::Array(items)) if items.len() <= MAX_WIDTH_ENTRIES => Ok(Cow::Borrowed(items)),
        Some(Object::Array(_)) => Err(Error::TooMany {
            what,
            limit: MAX_WIDTH_ENTRIES,
        }),
        Some(Object::Reference(id)) => document.with_object(*id, |object| {
            let Object::Array(items) = object else {
                return Err(Error::Malformed {
                    what: "/W or /W2 must be an array",
                    offset: None,
                });
            };
            if items.len() > MAX_WIDTH_ENTRIES {
                return Err(Error::TooMany {
                    what,
                    limit: MAX_WIDTH_ENTRIES,
                });
            }
            Ok(Cow::Owned(items.clone()))
        }),
        Some(_) => Err(Error::Malformed {
            what: "/W or /W2 must be an array",
            offset: None,
        }),
    }
}

/// Borrow a direct width list, or resolve an indirect one once and clone it
/// after bounding its length to the remaining aggregate width budget. `None`
/// means the entry is not an array (the scalar range form).
fn width_list<'a>(
    document: &Document,
    item: Option<&'a Object>,
    remaining_values: usize,
    group: usize,
    what: &'static str,
) -> crate::Result<Option<Cow<'a, [Object]>>> {
    let max_items = remaining_values.saturating_mul(group);
    match item {
        Some(Object::Array(list)) if list.len() <= max_items => Ok(Some(Cow::Borrowed(list))),
        Some(Object::Array(_)) => Err(Error::TooMany {
            what,
            limit: MAX_WIDTH_VALUES,
        }),
        Some(Object::Reference(id)) => document.with_object(*id, |object| match object {
            Object::Array(list) if list.len() <= max_items => Ok(Some(Cow::Owned(list.clone()))),
            Object::Array(_) => Err(Error::TooMany {
                what,
                limit: MAX_WIDTH_VALUES,
            }),
            _ => Ok(None),
        }),
        _ => Ok(None),
    }
}

/// Charge `count` retained width values against the aggregate ceiling.
fn retain_widths(total: &mut usize, count: usize, what: &'static str) -> crate::Result<()> {
    let next = total.checked_add(count).ok_or(Error::TooMany {
        what,
        limit: MAX_WIDTH_VALUES,
    })?;
    if next > MAX_WIDTH_VALUES {
        return Err(Error::TooMany {
            what,
            limit: MAX_WIDTH_VALUES,
        });
    }
    *total = next;
    Ok(())
}

/// Resolve a numeric entry without cloning an indirect object.
fn entry_number(
    document: &Document,
    item: Option<&Object>,
    what: &'static str,
) -> crate::Result<f64> {
    let value = match item {
        None => None,
        Some(Object::Reference(id)) => document.with_object(*id, |object| Ok(object.as_real()))?,
        Some(object) => object.as_real(),
    };
    value.ok_or(Error::Malformed { what, offset: None })
}
