//! Composite (Type 0) CID fonts: encoding CMaps, widths and glyph ids.

use std::rc::Rc;

use pdf2::{Dictionary, Document, Encoding, EncodingCMap, Object};

use crate::font::Font;
use crate::image::resolve;

/// A composite (Type 0) font: codes split by its CMap, CIDs mapped to glyph ids,
/// `/W`/`/DW` widths and the writing mode (9.7.4).
#[derive(Debug, Clone)]
pub(crate) struct CidFont {
    pub(crate) font: Font,
    to_gid: CidToGid,
    widths: CidWidths,
    /// `/W2`/`/DW2` vertical displacements (`9.7.4.3`), in thousandths of an em.
    vertical_widths: VerticalWidths,
    /// `/WMode 1`: the font writes vertically, so the pen advances down the page
    /// by each glyph's advance rather than across it (9.7.4.2).
    pub(crate) vertical: bool,
    /// `None` for the Identity-H/V fast path; `Some` for an embedded encoding CMap.
    pub(crate) encoding: Option<Rc<EncodingCMap>>,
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
        for (first, last, widths) in &self.widths.ranges {
            if cid >= *first && cid <= *last {
                let offset = usize::try_from(cid - *first).unwrap_or(usize::MAX);
                return if widths.len() == 1 {
                    widths[0]
                } else {
                    widths.get(offset).copied().unwrap_or(self.widths.default)
                } / 1000.0;
            }
        }
        self.widths.default / 1000.0
    }
}

/// Load a Type 0 font: Identity encoding or an embedded CMap stream, its
/// descendant CIDFontType2/CIDFontType0 program, `/W` widths and writing mode.
pub(crate) fn load(document: &Document, font: &Dictionary) -> Result<CidFont, &'static str> {
    // Identity-H and Identity-V are the two predefined identity CMaps; only
    // /Identity-V selects vertical writing, and any other name is an unshipped
    // CMap (9.7.5.2, Table 116).
    let (encoding, identity_vertical) = match font.get(b"Encoding") {
        Some(Object::Name(name)) => {
            let vertical = match name.as_slice() {
                b"Identity-H" => false,
                b"Identity-V" => true,
                _ => return Err("font:Type0-cmap"),
            };
            (None, vertical)
        }
        Some(Object::Reference(id)) => match document.get_object(*id) {
            Ok(Object::Name(name)) => {
                let vertical = match name.as_slice() {
                    b"Identity-H" => false,
                    b"Identity-V" => true,
                    _ => return Err("font:Type0-cmap"),
                };
                (None, vertical)
            }
            Ok(Object::Stream(_)) => {
                let data = document.stream_data(*id).map_err(|_| "font:Type0-cmap")?;
                let cmap = EncodingCMap::parse(&data).map_err(|_| "font:Type0-cmap")?;
                (Some(Rc::new(cmap)), false)
            }
            _ => return Err("font:Type0-cmap"),
        },
        Some(Object::Stream(stream)) => {
            let data = document
                .decode_stream(stream)
                .map_err(|_| "font:Type0-cmap")?;
            let cmap = EncodingCMap::parse(&data).map_err(|_| "font:Type0-cmap")?;
            (Some(Rc::new(cmap)), false)
        }
        _ => return Err("font:Type0-cmap"),
    };
    let descendant = match resolve(document, font.get(b"DescendantFonts")) {
        Ok(Object::Array(items)) => items
            .first()
            .and_then(|item| resolve(document, Some(item)).ok()),
        _ => None,
    };
    let Some(Object::Dictionary(descendant)) = descendant else {
        return Err("font:Type0-descendant");
    };
    let subtype = match descendant.get(b"Subtype") {
        Some(Object::Name(name)) => name.clone(),
        _ => Vec::new(),
    };
    // CIDFontType2 is TrueType, CIDFontType0 is CFF; both draw once the
    // program is wrapped, so the only difference here is which descriptor
    // entry carries it.
    if subtype != b"CIDFontType2" && subtype != b"CIDFontType0" {
        return Err("font:CIDFontType0-unknown");
    }
    let is_cff = subtype == b"CIDFontType0";
    let program = descendant
        .get(b"FontDescriptor")
        .and_then(|descriptor| resolve(document, Some(descriptor)).ok())
        .and_then(|descriptor| match descriptor {
            Object::Dictionary(descriptor) => {
                let entry: &[u8] = if is_cff { b"FontFile3" } else { b"FontFile2" };
                descriptor.get(entry).and_then(|file| match file {
                    Object::Reference(id) => document.stream_data(*id).ok(),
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
        return Err("font:Type0-no-program");
    };
    // Read the entry unresolved: resolving it would dereference the stream
    // reference and lose the id the bytes are behind.
    let to_gid = match descendant.get(b"CIDToGIDMap") {
        Some(Object::Name(name)) if name == b"Identity" => CidToGid::Identity,
        Some(Object::Reference(id)) => document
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
    let descendant_wmode = descendant
        .get(b"WMode")
        .and_then(Object::as_integer)
        .unwrap_or(0)
        == 1;
    let vertical = descendant_wmode
        || identity_vertical
        || encoding.as_ref().is_some_and(|cmap| cmap.vertical());
    Ok(CidFont {
        font: program,
        to_gid,
        widths: cid_widths(document, &descendant),
        vertical_widths: vertical_widths(document, &descendant),
        vertical,
        encoding,
    })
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
        for (first, last, widths) in &self.ranges {
            if cid >= *first && cid <= *last {
                let offset = usize::try_from(cid - *first).unwrap_or(usize::MAX);
                return if widths.len() == 1 {
                    widths[0]
                } else {
                    widths.get(offset).copied().unwrap_or(self.default)
                };
            }
        }
        self.default
    }
}

fn vertical_widths(document: &Document, descendant: &Dictionary) -> VerticalWidths {
    let mut metrics = VerticalWidths::default();
    let number = |item: Option<&Object>| {
        item.and_then(|item| resolve(document, Some(item)).ok())
            .and_then(|item| item.as_real())
    };
    if let Ok(Object::Array(items)) = resolve(document, descendant.get(b"DW2"))
        && let Some(w1y) = number(items.get(1))
        && w1y.is_finite()
    {
        metrics.default = w1y;
    }
    let Ok(Object::Array(items)) = resolve(document, descendant.get(b"W2")) else {
        return metrics;
    };
    let mut index = 0;
    while index < items.len() {
        let Some(first) =
            number(items.get(index)).filter(|value| value.is_finite() && *value >= 0.0)
        else {
            break;
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let start = first as u32;
        match resolve(document, items.get(index + 1)) {
            Ok(Object::Array(list)) => {
                if list.len() % 3 == 0 {
                    let run: Vec<f64> = list
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .filter_map(|group| number(group.first()))
                        .filter(|value| value.is_finite())
                        .collect();
                    if !run.is_empty() && run.len() * 3 == list.len() {
                        let end = start.saturating_add(run.len() as u32 - 1);
                        metrics.ranges.push((start, end, run));
                    }
                }
                index += 2;
            }
            Ok(_) => {
                let (Some(last), Some(w1y)) =
                    (number(items.get(index + 1)), number(items.get(index + 2)))
                else {
                    break;
                };
                if last < 0.0 || !last.is_finite() || !w1y.is_finite() {
                    break;
                }
                let span = (last - first).max(0.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let end = start.saturating_add(span as u32);
                metrics.ranges.push((start, end, vec![w1y]));
                index += 5;
            }
            Err(_) => break,
        }
    }
    metrics.ranges.sort_by_key(|(first, ..)| *first);
    metrics
}

/// `/W` runs and `/DW` from a CID font dictionary (9.7.4.3).
fn cid_widths(document: &Document, descendant: &Dictionary) -> CidWidths {
    let mut ranges = vec![];
    if let Ok(Object::Array(items)) = resolve(document, descendant.get(b"W")) {
        let number = |item: Option<&Object>| {
            item.and_then(|item| resolve(document, Some(item)).ok())
                .and_then(|item| item.as_real())
        };
        let mut index = 0;
        while index + 1 < items.len() {
            let Some(first) = number(items.get(index)) else {
                break;
            };
            let start = first as u32;
            let next = resolve(document, items.get(index + 1));
            match next {
                Ok(Object::Array(list)) => {
                    if !list.is_empty() {
                        let widths: Vec<f64> = list
                            .iter()
                            .map(|w| number(Some(w)).unwrap_or(0.0))
                            .collect();
                        let end = start.saturating_add(widths.len() as u32 - 1);
                        ranges.push((start, end, widths));
                    }
                    index += 2;
                }
                Ok(_) => {
                    let Some(last) = number(items.get(index + 1)) else {
                        break;
                    };
                    let Some(width) = number(items.get(index + 2)) else {
                        break;
                    };
                    // Store one width across the whole run without expanding it.
                    let span = (last - first).max(0.0);
                    let end = start.saturating_add(span as u32);
                    ranges.push((start, end, vec![width]));
                    index += 3;
                }
                Err(_) => break,
            }
        }
    }
    let default = number_of(document, descendant.get(b"DW")).unwrap_or(1000.0);
    CidWidths { ranges, default }
}

fn number_of(document: &Document, object: Option<&Object>) -> Option<f64> {
    let object = object?;
    resolve(document, Some(object)).ok()?.as_real()
}
