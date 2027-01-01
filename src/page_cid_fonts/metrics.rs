//! Bounded `/W`, `/DW2` and `/W2` metric readers for CID fonts (§9.7.4.3).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_inventory::{check_entries, resolve};

/// Most explicit width values or vertical metric groups one CID font may keep.
const MAX_WIDTH_VALUES: usize = 65_536;

/// One entry of a `/W` CID glyph-width array (§9.7.4.3).
#[derive(Debug, Clone, PartialEq)]
pub enum CidWidthEntry {
    /// `c [w1 w2 ...]`: consecutive CIDs starting at `first_cid`, in glyph
    /// space units.
    Consecutive {
        /// First CID of the run.
        first_cid: i64,
        /// Widths for `first_cid`, `first_cid + 1`, ... in order.
        widths: Vec<f64>,
    },
    /// `c_first c_last w`: one width for every CID in `first_cid..=last_cid`.
    Range {
        /// First CID of the range.
        first_cid: i64,
        /// Last CID of the range, not less than `first_cid`.
        last_cid: i64,
        /// Width shared by every CID in the range.
        width: f64,
    },
}

/// A `/W2` vertical metric triple `[w1y v1x v1y]` (§9.7.4.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CidVerticalMetrics {
    /// `w1y`: vertical displacement in glyph space units.
    pub w1y: f64,
    /// `v1x`: horizontal component of the glyph's vertical origin.
    pub v1x: f64,
    /// `v1y`: vertical component of the glyph's vertical origin.
    pub v1y: f64,
}

/// Default vertical metrics from `/DW2` (§9.7.4.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CidDefaultVerticalMetrics {
    /// `v1y`: default vertical origin, usually `880`.
    pub v1y: f64,
    /// `w1y`: default vertical displacement, usually `-1000`.
    pub w1y: f64,
}

/// One entry of a `/W2` CID vertical-metrics array (§9.7.4.3).
#[derive(Debug, Clone, PartialEq)]
pub enum CidVerticalEntry {
    /// `c [w1y v1x v1y ...]`: consecutive CIDs starting at `first_cid`.
    Consecutive {
        /// First CID of the run.
        first_cid: i64,
        /// Metric triples for `first_cid`, `first_cid + 1`, ... in order.
        metrics: Vec<CidVerticalMetrics>,
    },
    /// `c_first c_last w1y v1x v1y`: one metric triple for every CID in
    /// `first_cid..=last_cid`.
    Range {
        /// First CID of the range.
        first_cid: i64,
        /// Last CID of the range, not less than `first_cid`.
        last_cid: i64,
        /// Metric triple shared by every CID in the range.
        metrics: CidVerticalMetrics,
    },
}

/// `/W` glyph widths in array order.
pub(super) fn widths_entry(
    document: &Document,
    dict: &Dictionary,
) -> Result<Option<Vec<CidWidthEntry>>> {
    let Some(value) = dict.get(b"W") else {
        return Ok(None);
    };
    let Some(items) = array_entry(document, value, "a CID font /W entry must be an array")? else {
        return Ok(None);
    };
    check_entries(items.len(), "a CID font /W entries")?;
    let mut entries = Vec::new();
    let mut retained = 0_usize;
    let mut index = 0;
    while index < items.len() {
        let first = cid_entry(document, items.get(index))?;
        index += 1;
        let Some(next) = items.get(index) else {
            return Err(Error::malformed(
                "a CID font /W entry is neither a width array nor a CID range",
            ));
        };
        match resolve(document, next)? {
            Object::Array(list) => {
                check_entries(list.len(), "a CID font /W width array entries")?;
                retain_values(&mut retained, list.len(), "CID font /W width values")?;
                let mut widths = Vec::with_capacity(list.len());
                for item in &list {
                    widths.push(number_entry(
                        document,
                        Some(item),
                        "a CID font /W width must be a finite number",
                    )?);
                }
                entries.push(CidWidthEntry::Consecutive {
                    first_cid: first,
                    widths,
                });
                index += 1;
            }
            Object::Integer(last) => {
                if last < first {
                    return Err(Error::malformed(
                        "a CID font /W range must end at or after its first CID",
                    ));
                }
                let width = number_entry(
                    document,
                    items.get(index + 1),
                    "a CID font /W range width must be a finite number",
                )?;
                entries.push(CidWidthEntry::Range {
                    first_cid: first,
                    last_cid: last,
                    width,
                });
                index += 2;
            }
            _ => {
                return Err(Error::malformed(
                    "a CID font /W entry is neither a width array nor a CID range",
                ));
            }
        }
    }
    Ok(Some(entries))
}

/// `/DW2` default vertical metrics `[v1y w1y]`.
pub(super) fn default_vertical_metrics(
    document: &Document,
    dict: &Dictionary,
) -> Result<Option<CidDefaultVerticalMetrics>> {
    let Some(value) = dict.get(b"DW2") else {
        return Ok(None);
    };
    let Some(items) = array_entry(
        document,
        value,
        "a CID font /DW2 entry must be an array of two numbers",
    )?
    else {
        return Ok(None);
    };
    if items.len() != 2 {
        return Err(Error::malformed(
            "a CID font /DW2 entry must be an array of two numbers",
        ));
    }
    Ok(Some(CidDefaultVerticalMetrics {
        v1y: number_entry(
            document,
            items.first(),
            "a CID font /DW2 entry must be an array of two numbers",
        )?,
        w1y: number_entry(
            document,
            items.get(1),
            "a CID font /DW2 entry must be an array of two numbers",
        )?,
    }))
}

/// `/W2` vertical metrics in array order.
pub(super) fn vertical_widths_entry(
    document: &Document,
    dict: &Dictionary,
) -> Result<Option<Vec<CidVerticalEntry>>> {
    let Some(value) = dict.get(b"W2") else {
        return Ok(None);
    };
    let Some(items) = array_entry(document, value, "a CID font /W2 entry must be an array")? else {
        return Ok(None);
    };
    check_entries(items.len(), "a CID font /W2 entries")?;
    let mut entries = Vec::new();
    let mut retained = 0_usize;
    let mut index = 0;
    while index < items.len() {
        let first = cid_entry(document, items.get(index))?;
        index += 1;
        let Some(next) = items.get(index) else {
            return Err(Error::malformed(
                "a CID font /W2 entry is neither a metric array nor a CID range",
            ));
        };
        match resolve(document, next)? {
            Object::Array(list) => {
                check_entries(list.len(), "a CID font /W2 metric array entries")?;
                if !list.len().is_multiple_of(3) {
                    return Err(Error::malformed(
                        "a CID font /W2 metric array must hold groups of three numbers",
                    ));
                }
                retain_values(&mut retained, list.len() / 3, "CID font /W2 metric groups")?;
                let mut metrics = Vec::with_capacity(list.len() / 3);
                for group in list.as_chunks::<3>().0 {
                    metrics.push(vertical_metrics(
                        document,
                        group.first(),
                        group.get(1),
                        group.get(2),
                    )?);
                }
                entries.push(CidVerticalEntry::Consecutive {
                    first_cid: first,
                    metrics,
                });
                index += 1;
            }
            Object::Integer(last) => {
                if last < first {
                    return Err(Error::malformed(
                        "a CID font /W2 range must end at or after its first CID",
                    ));
                }
                let metrics = vertical_metrics(
                    document,
                    items.get(index + 1),
                    items.get(index + 2),
                    items.get(index + 3),
                )?;
                entries.push(CidVerticalEntry::Range {
                    first_cid: first,
                    last_cid: last,
                    metrics,
                });
                index += 4;
            }
            _ => {
                return Err(Error::malformed(
                    "a CID font /W2 entry is neither a metric array nor a CID range",
                ));
            }
        }
    }
    Ok(Some(entries))
}

/// Read one `[w1y v1x v1y]` triple.
fn vertical_metrics(
    document: &Document,
    w1y: Option<&Object>,
    v1x: Option<&Object>,
    v1y: Option<&Object>,
) -> Result<CidVerticalMetrics> {
    Ok(CidVerticalMetrics {
        w1y: number_entry(
            document,
            w1y,
            "a CID font /W2 metric must be a finite number",
        )?,
        v1x: number_entry(
            document,
            v1x,
            "a CID font /W2 metric must be a finite number",
        )?,
        v1y: number_entry(
            document,
            v1y,
            "a CID font /W2 metric must be a finite number",
        )?,
    })
}

/// Resolve an array entry, mapping null to `None`.
fn array_entry(
    document: &Document,
    value: &Object,
    what: &'static str,
) -> Result<Option<Vec<Object>>> {
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Array(items) => Ok(Some(items)),
        _ => Err(Error::malformed(what)),
    }
}

/// A non-negative integer CID at the start of a metric entry.
fn cid_entry(document: &Document, value: Option<&Object>) -> Result<i64> {
    let cid = integer_entry(
        document,
        value,
        "a CID font metric entry must start with a non-negative CID",
    )?;
    if cid < 0 {
        return Err(Error::malformed(
            "a CID font metric entry must start with a non-negative CID",
        ));
    }
    Ok(cid)
}

/// Refuse retaining more width values or vertical metric groups than bounded.
fn retain_values(retained: &mut usize, count: usize, what: &'static str) -> Result<()> {
    *retained = retained.saturating_add(count);
    if *retained > MAX_WIDTH_VALUES {
        return Err(Error::TooMany {
            what,
            limit: MAX_WIDTH_VALUES,
        });
    }
    Ok(())
}

/// An integer value, refusing null or other types.
fn integer_entry(document: &Document, value: Option<&Object>, what: &'static str) -> Result<i64> {
    let Some(value) = value else {
        return Err(Error::malformed(what));
    };
    match resolve(document, value)? {
        Object::Integer(value) => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

/// A finite number value (integer or real).
fn number_entry(document: &Document, value: Option<&Object>, what: &'static str) -> Result<f64> {
    let Some(value) = value else {
        return Err(Error::malformed(what));
    };
    match resolve(document, value)? {
        Object::Integer(value) => Ok(value as f64),
        Object::Real(value) if value.is_finite() => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}
