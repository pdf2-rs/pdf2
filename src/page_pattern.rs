//! Page `/Resources /Pattern` tiling and shading pattern resource details
//! (§8.7.3 Table 75, §8.7.4.1 Table 75).
//!
//! [`Document::page_pattern_resources`] reads each named pattern resource in a
//! page's effective `/Resources /Pattern` dictionary. Tiling
//! (`/PatternType 1`) patterns report `/PaintType`, `/TilingType`, `/BBox`,
//! `/XStep`, `/YStep`, `/Resources`, `/Matrix` and optional stream content;
//! shading (`/PatternType 2`) patterns report `/Shading`, `/Matrix` and
//! `/ExtGState`. [`PatternResourceDetail`] is the parallel value used by
//! [`set_page_pattern_resource`](crate::MutableDocument::set_page_pattern_resource)
//! and
//! [`clear_page_pattern_resource`](crate::MutableDocument::clear_page_pattern_resource).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// Most entries in a page `/Pattern` resource dictionary or a pattern
/// dictionary.
pub(crate) const MAX_PATTERN_ENTRIES: usize = 4096;
/// Longest indirect reference chain followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;

/// Details of one named page `/Resources /Pattern` resource (Table 75).
///
/// A tiling pattern (`pattern_type == 1`) carries `paint_type`, `tiling_type`,
/// `bbox`, `x_step`, `y_step` and optional `resources`; `stream` holds the
/// decoded content-stream bytes when the resource entry is a stream. A shading
/// pattern (`pattern_type == 2`) carries `shading` and optional `ext_gstate`.
/// The fields for the other pattern type are `None`.
///
/// The same value is the authoring payload for
/// [`MutableDocument::set_page_pattern_resource`](crate::MutableDocument::set_page_pattern_resource);
/// `name` and `object` are read-only metadata and are ignored when writing.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternResourceDetail {
    /// Resource name in `/Resources /Pattern`.
    pub name: String,
    /// The resource entry's indirect object id, when it is a reference.
    pub object: Option<ObjectId>,
    /// `/PatternType`: `1` tiling, `2` shading.
    pub pattern_type: i64,
    /// `/PaintType` of a tiling pattern: `1` coloured, `2` uncoloured.
    pub paint_type: Option<i64>,
    /// `/TilingType` of a tiling pattern: `1`, `2` or `3`.
    pub tiling_type: Option<i64>,
    /// `/BBox` of a tiling pattern, normalised like other boxes.
    pub bbox: Option<Rect>,
    /// `/XStep` of a tiling pattern, never zero.
    pub x_step: Option<f64>,
    /// `/YStep` of a tiling pattern, never zero.
    pub y_step: Option<f64>,
    /// Resolved `/Resources` dictionary of a tiling pattern, when present.
    pub resources: Option<Dictionary>,
    /// `/Matrix` as six finite numbers, `None` when absent or null.
    pub matrix: Option<[f64; 6]>,
    /// Resolved `/Shading` dictionary or stream of a shading pattern, with
    /// nested references preserved.
    pub shading: Option<Object>,
    /// Object id named by an indirect shading pattern `/Shading` entry.
    pub shading_object: Option<ObjectId>,
    /// Resolved `/ExtGState` dictionary of a shading pattern, when present.
    pub ext_gstate: Option<Dictionary>,
    /// Decoded pattern stream content when the resource entry is a stream.
    pub stream: Option<Vec<u8>>,
}

/// The parsed fields of one pattern dictionary.
pub(crate) struct ParsedPattern {
    pub(crate) pattern_type: i64,
    pub(crate) paint_type: Option<i64>,
    pub(crate) tiling_type: Option<i64>,
    pub(crate) bbox: Option<Rect>,
    pub(crate) x_step: Option<f64>,
    pub(crate) y_step: Option<f64>,
    pub(crate) resources: Option<Dictionary>,
    pub(crate) matrix: Option<[f64; 6]>,
    pub(crate) shading: Option<Object>,
    pub(crate) shading_object: Option<ObjectId>,
    pub(crate) ext_gstate: Option<Dictionary>,
}

/// Follow an indirect reference chain, refusing over-deep chains and cycles.
pub(crate) fn resolve_pattern_chain<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<Option<Object>> {
    let mut current = value.clone();
    for _ in 0..MAX_REFERENCE_DEPTH {
        match current {
            Object::Reference(id) => current = source.get_object(id)?,
            Object::Null => return Ok(None),
            other => return Ok(Some(other)),
        }
    }
    match current {
        Object::Reference(_) => Err(Error::malformed(
            "a /Pattern indirect reference chain is too deep",
        )),
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

fn check_dictionary_entries(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.entries().len() > MAX_PATTERN_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_PATTERN_ENTRIES,
        });
    }
    Ok(())
}

fn required_integer<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    missing: &'static str,
    invalid: &'static str,
) -> Result<i64> {
    let value = dict.get(key).ok_or_else(|| Error::malformed(missing))?;
    match resolve_pattern_chain(source, value)? {
        Some(Object::Integer(number)) => Ok(number),
        _ => Err(Error::malformed(invalid)),
    }
}

fn integer_in<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    allowed: &[i64],
    missing: &'static str,
    invalid: &'static str,
) -> Result<i64> {
    let value = required_integer(source, dict, key, missing, invalid)?;
    if allowed.contains(&value) {
        Ok(value)
    } else {
        Err(Error::malformed(invalid))
    }
}

fn required_number<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    missing: &'static str,
    invalid: &'static str,
) -> Result<f64> {
    let value = dict.get(key).ok_or_else(|| Error::malformed(missing))?;
    match resolve_pattern_chain(source, value)? {
        Some(Object::Integer(number)) => Ok(number as f64),
        Some(Object::Real(number)) if number.is_finite() => Ok(number),
        _ => Err(Error::malformed(invalid)),
    }
}

fn parse_bbox<S: ObjectSource + ?Sized>(source: &S, value: &Object) -> Result<Rect> {
    const WHAT: &str = "a tiling pattern /BBox must be an array of four finite numbers";
    let Some(Object::Array(items)) = resolve_pattern_chain(source, value)? else {
        return Err(Error::malformed(WHAT));
    };
    if items.len() != 4 {
        return Err(Error::malformed(WHAT));
    }
    let mut values = [0.0_f64; 4];
    for (slot, item) in values.iter_mut().zip(&items) {
        *slot = match resolve_pattern_chain(source, item)? {
            Some(Object::Integer(number)) => number as f64,
            Some(Object::Real(number)) if number.is_finite() => number,
            _ => return Err(Error::malformed(WHAT)),
        };
    }
    let bbox = Rect::new(values[0], values[1], values[2], values[3]);
    if !bbox.width().is_finite() || !bbox.height().is_finite() {
        return Err(Error::malformed(
            "a tiling pattern /BBox must have finite extents",
        ));
    }
    Ok(bbox)
}

fn parse_matrix<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<[f64; 6]>> {
    const WHAT: &str = "a pattern /Matrix must be an array of six finite numbers";
    let Some(value) = dict.get(b"Matrix") else {
        return Ok(None);
    };
    let Some(resolved) = resolve_pattern_chain(source, value)? else {
        return Ok(None);
    };
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(WHAT));
    };
    if items.len() != 6 {
        return Err(Error::malformed(WHAT));
    }
    let mut matrix = [0.0_f64; 6];
    for (slot, item) in matrix.iter_mut().zip(&items) {
        *slot = match resolve_pattern_chain(source, item)? {
            Some(Object::Integer(number)) => number as f64,
            Some(Object::Real(number)) if number.is_finite() => number,
            _ => return Err(Error::malformed(WHAT)),
        };
    }
    Ok(Some(matrix))
}

fn optional_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve_pattern_chain(source, value)? {
        None => Ok(None),
        Some(Object::Dictionary(inner)) => {
            check_dictionary_entries(&inner, what)?;
            Ok(Some(inner))
        }
        Some(_) => Err(Error::malformed(what)),
    }
}

fn parse_shading<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<(Option<Object>, Option<ObjectId>)> {
    let Some(value) = dict.get(b"Shading") else {
        return Err(Error::malformed(
            "a shading pattern is missing its /Shading entry",
        ));
    };
    let shading_object = value.as_reference();
    let Some(resolved) = resolve_pattern_chain(source, value)? else {
        return Err(Error::malformed(
            "a shading pattern /Shading must resolve to a dictionary or stream",
        ));
    };
    match resolved {
        Object::Dictionary(inner) => {
            check_dictionary_entries(&inner, "a pattern /Shading dictionary's entries")?;
            Ok((Some(Object::Dictionary(inner)), shading_object))
        }
        Object::Stream(stream) => {
            check_dictionary_entries(
                stream.dict(),
                "a pattern /Shading stream dictionary's entries",
            )?;
            Ok((Some(Object::Stream(stream)), shading_object))
        }
        _ => Err(Error::malformed(
            "a shading pattern /Shading must resolve to a dictionary or stream",
        )),
    }
}

/// Validate and read one resolved pattern dictionary.
pub(crate) fn parse_pattern_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<ParsedPattern> {
    check_dictionary_entries(dict, "a pattern dictionary's entries")?;
    if let Some(value) = dict.get(b"Type") {
        match resolve_pattern_chain(source, value)? {
            None => {}
            Some(Object::Name(name)) if name.as_slice() == b"Pattern" => {}
            Some(_) => {
                return Err(Error::malformed("a pattern /Type entry must be /Pattern"));
            }
        }
    }
    let pattern_type = required_integer(
        source,
        dict,
        b"PatternType",
        "a pattern dictionary is missing /PatternType",
        "a pattern /PatternType must be an integer",
    )?;
    let mut parsed = ParsedPattern {
        pattern_type,
        paint_type: None,
        tiling_type: None,
        bbox: None,
        x_step: None,
        y_step: None,
        resources: None,
        matrix: parse_matrix(source, dict)?,
        shading: None,
        shading_object: None,
        ext_gstate: None,
    };
    match pattern_type {
        1 => {
            parsed.paint_type = Some(integer_in(
                source,
                dict,
                b"PaintType",
                &[1, 2],
                "a tiling pattern is missing /PaintType",
                "a tiling pattern /PaintType must be 1 or 2",
            )?);
            parsed.tiling_type = Some(integer_in(
                source,
                dict,
                b"TilingType",
                &[1, 2, 3],
                "a tiling pattern is missing /TilingType",
                "a tiling pattern /TilingType must be 1, 2 or 3",
            )?);
            let bbox_value = dict
                .get(b"BBox")
                .ok_or_else(|| Error::malformed("a tiling pattern is missing /BBox"))?;
            parsed.bbox = Some(parse_bbox(source, bbox_value)?);
            let x_step = required_number(
                source,
                dict,
                b"XStep",
                "a tiling pattern is missing /XStep",
                "a tiling pattern /XStep must be a finite number",
            )?;
            if x_step == 0.0 {
                return Err(Error::malformed("a tiling pattern /XStep must not be zero"));
            }
            let y_step = required_number(
                source,
                dict,
                b"YStep",
                "a tiling pattern is missing /YStep",
                "a tiling pattern /YStep must be a finite number",
            )?;
            if y_step == 0.0 {
                return Err(Error::malformed("a tiling pattern /YStep must not be zero"));
            }
            parsed.x_step = Some(x_step);
            parsed.y_step = Some(y_step);
            parsed.resources = optional_dictionary(
                source,
                dict,
                b"Resources",
                "a tiling pattern /Resources entry must be a dictionary",
            )?;
        }
        2 => {
            let (shading, shading_object) = parse_shading(source, dict)?;
            parsed.shading = shading;
            parsed.shading_object = shading_object;
            parsed.ext_gstate = optional_dictionary(
                source,
                dict,
                b"ExtGState",
                "a shading pattern /ExtGState entry must be a dictionary",
            )?;
        }
        _ => {
            return Err(Error::malformed("a pattern /PatternType must be 1 or 2"));
        }
    }
    Ok(parsed)
}

/// Resolve one `/Pattern` map entry to a dictionary, refusing malformed
/// entries and reporting whether the entry was a stream.
pub(crate) fn resolved_pattern_entry<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<Option<(Option<ObjectId>, Dictionary, bool)>> {
    let object = value.as_reference();
    let Some(resolved) = resolve_pattern_chain(source, value)? else {
        return Ok(None);
    };
    match resolved {
        Object::Dictionary(dict) => Ok(Some((object, dict, false))),
        Object::Stream(stream) => Ok(Some((object, stream.dict().clone(), true))),
        _ => Err(Error::malformed(
            "a /Pattern resource entry must be a dictionary or stream",
        )),
    }
}

impl Document {
    /// Read page `index`'s effective `/Resources /Pattern` pattern resources
    /// (§8.7.3 Table 75, §8.7.4.1 Table 75).
    ///
    /// Entries are returned in the `/Pattern` dictionary's order, resolving
    /// indirect resource dictionaries, pattern objects and entry values. An
    /// absent `/Resources` or `/Pattern`, a `null` map or a named entry that
    /// resolves to `null` yields no entry. Tiling patterns (`/PatternType 1`)
    /// must carry `/PaintType` 1 or 2, `/TilingType` 1, 2 or 3, a four-number
    /// finite `/BBox`, finite nonzero `/XStep` and `/YStep`, optional
    /// dictionary `/Resources` and optional six-number finite `/Matrix`;
    /// a stream entry's content is decoded into
    /// [`PatternResourceDetail::stream`]. Shading patterns (`/PatternType 2`)
    /// must carry a `/Shading` dictionary or stream and optional dictionary
    /// `/ExtGState` and six-number finite `/Matrix`. Names over 4096 bytes,
    /// more than 4096 `/Pattern` entries or pattern-dictionary entries, a
    /// non-dictionary `/Pattern`, non-finite numbers, unknown/out-of-range
    /// `/PatternType`, `/PaintType` or `/TilingType`, a zero step, a cyclic or
    /// over-deep reference chain, a malformed `/Shading` reference and an
    /// out-of-range page index are refused.
    pub fn page_pattern_resources(&self, index: usize) -> Result<Vec<PatternResourceDetail>> {
        let resources = match self.with_page(index, |page| Ok(page.resources.clone()))? {
            Some(resources) => resources,
            None => return Ok(Vec::new()),
        };
        let Some(value) = resources.get(b"Pattern") else {
            return Ok(Vec::new());
        };
        let map = match resolve_pattern_chain(self, value)? {
            None => return Ok(Vec::new()),
            Some(Object::Dictionary(map)) => map,
            Some(_) => {
                return Err(Error::malformed("/Resources /Pattern must be a dictionary"));
            }
        };
        check_dictionary_entries(&map, "/Pattern entries")?;
        let mut out = Vec::with_capacity(map.entries().len());
        for (name, value) in map.iter() {
            if name.is_empty() {
                return Err(Error::malformed(
                    "a /Pattern resource name must not be empty",
                ));
            }
            let name_text = caps::bytes(name)?;
            let Some((object, dict, is_stream)) = resolved_pattern_entry(self, value)? else {
                continue;
            };
            let parsed = parse_pattern_dictionary(self, &dict)?;
            let stream = if is_stream {
                match resolve_pattern_chain(self, value)? {
                    Some(Object::Stream(stream)) => Some(self.decode_stream(&stream)?),
                    _ => None,
                }
            } else {
                None
            };
            out.push(PatternResourceDetail {
                name: name_text,
                object,
                pattern_type: parsed.pattern_type,
                paint_type: parsed.paint_type,
                tiling_type: parsed.tiling_type,
                bbox: parsed.bbox,
                x_step: parsed.x_step,
                y_step: parsed.y_step,
                resources: parsed.resources,
                matrix: parsed.matrix,
                shading: parsed.shading,
                shading_object: parsed.shading_object,
                ext_gstate: parsed.ext_gstate,
                stream,
            });
        }
        Ok(out)
    }
}
