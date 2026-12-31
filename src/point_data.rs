//! Point data dictionaries `/PtData` (§12.9.1, Table 272).
//!
//! A point data dictionary is carried by a page viewport (`/VP`, Table 265)
//! and describes an array of points in latitude, longitude and altitude order
//! named by `/Names`. The viewport model keeps `/PtData` as an opaque
//! dictionary; this module interprets it through a parallel [`PointData`] type
//! without changing [`crate::Viewport`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Ceiling on the points in a point data `/XPTS` array.
///
/// Each point is an array of three numbers; the ceiling matches the reader's
/// 4,096 entry limit for arrays and dictionaries in a viewport.
pub const MAX_POINT_DATA_POINTS: usize = 4096;

/// The required number of coordinate names in `/Names`.
const NAMES_LEN: usize = 3;

/// Point data entries from a page viewport's `/PtData` dictionary
/// (§12.9.1, Table 272).
///
/// `names` lists the meaning of each coordinate in order and must be a
/// permutation of `LAT`, `LON` and `ALT`; the matching `xpts` entries carry
/// three finite numbers in that same order. `subtype` is the optional
/// `/Subtype` name, which is `Cloud` when present; `None` leaves the spec's
/// default `/Cloud` implicit.
#[derive(Debug, Clone, PartialEq)]
pub struct PointData {
    /// `/Subtype` name, which must be `Cloud` when present.
    pub subtype: Option<String>,
    /// `/Names` coordinate names in point order: `LAT`, `LON` and `ALT`.
    pub names: Vec<String>,
    /// `/XPTS` points, each holding latitude, longitude and altitude in the
    /// order given by `names`.
    pub xpts: Vec<[f64; NAMES_LEN]>,
}

fn name_index(name: &str) -> Option<usize> {
    match name {
        "LAT" => Some(0),
        "LON" => Some(1),
        "ALT" => Some(2),
        _ => None,
    }
}

/// Validate a point data `/Names` list: exactly `LAT`, `LON` and `ALT`, in
/// any order, without repetition.
pub(crate) fn validate_names(names: &[String]) -> Result<()> {
    if names.len() != NAMES_LEN {
        return Err(Error::malformed(
            "a point data /Names array must name LAT, LON and ALT",
        ));
    }
    let mut seen = [false; NAMES_LEN];
    for name in names {
        let Some(index) = name_index(name) else {
            return Err(Error::malformed(
                "a point data /Names entry must be LAT, LON or ALT",
            ));
        };
        if seen[index] {
            return Err(Error::malformed(
                "a point data /Names array must not repeat a name",
            ));
        }
        seen[index] = true;
    }
    Ok(())
}

/// Validate a [`PointData`] value before it is written or after it is read.
pub(crate) fn validate_point_data(data: &PointData) -> Result<()> {
    if let Some(subtype) = &data.subtype
        && subtype != "Cloud"
    {
        return Err(Error::malformed("a point data /Subtype must be /Cloud"));
    }
    validate_names(&data.names)?;
    if data.xpts.len() > MAX_POINT_DATA_POINTS {
        return Err(Error::TooMany {
            what: "point data /XPTS entries",
            limit: MAX_POINT_DATA_POINTS,
        });
    }
    for point in &data.xpts {
        if point.iter().any(|value| !value.is_finite()) {
            return Err(Error::malformed(
                "point data /XPTS coordinates must be finite",
            ));
        }
    }
    Ok(())
}

fn parse_names(source: &impl ObjectSource, dict: &Dictionary) -> Result<Vec<String>> {
    let value = dict
        .get(b"Names")
        .ok_or_else(|| Error::malformed("a point data dictionary is missing /Names"))?;
    let Some(Object::Array(items)) = source.resolve_shallow(Some(value))? else {
        return Err(Error::malformed("a point data /Names must be an array"));
    };
    if items.len() != NAMES_LEN {
        return Err(Error::malformed(
            "a point data /Names array must name LAT, LON and ALT",
        ));
    }
    let mut names = Vec::with_capacity(NAMES_LEN);
    for item in &items {
        let Some(Object::Name(bytes)) = source.resolve_shallow(Some(item))? else {
            return Err(Error::malformed("a point data /Names entry must be a name"));
        };
        names.push(caps::bytes(&bytes)?);
    }
    validate_names(&names)?;
    Ok(names)
}

fn parse_number(source: &impl ObjectSource, value: &Object) -> Result<f64> {
    let number = match source.resolve_shallow(Some(value))? {
        Some(Object::Integer(number)) => number as f64,
        Some(Object::Real(number)) => number,
        _ => {
            return Err(Error::malformed(
                "a point data /XPTS coordinate must be a number",
            ));
        }
    };
    if !number.is_finite() {
        return Err(Error::malformed(
            "point data /XPTS coordinates must be finite",
        ));
    }
    Ok(number)
}

fn parse_xpts(source: &impl ObjectSource, dict: &Dictionary) -> Result<Vec<[f64; NAMES_LEN]>> {
    let value = dict
        .get(b"XPTS")
        .ok_or_else(|| Error::malformed("a point data dictionary is missing /XPTS"))?;
    // Check a direct array's length before resolving clones every entry.
    if let Object::Array(items) = value
        && items.len() > MAX_POINT_DATA_POINTS
    {
        return Err(Error::TooMany {
            what: "point data /XPTS entries",
            limit: MAX_POINT_DATA_POINTS,
        });
    }
    let Some(Object::Array(items)) = source.resolve_shallow(Some(value))? else {
        return Err(Error::malformed("a point data /XPTS must be an array"));
    };
    if items.len() > MAX_POINT_DATA_POINTS {
        return Err(Error::TooMany {
            what: "point data /XPTS entries",
            limit: MAX_POINT_DATA_POINTS,
        });
    }
    let mut points = Vec::with_capacity(items.len());
    for item in &items {
        // Check a direct point array's length before resolving clones it.
        if let Object::Array(coords) = item
            && coords.len() != NAMES_LEN
        {
            return Err(Error::malformed(
                "a point data /XPTS entry must be an array of three numbers",
            ));
        }
        let Some(Object::Array(coords)) = source.resolve_shallow(Some(item))? else {
            return Err(Error::malformed(
                "a point data /XPTS entry must be an array of three numbers",
            ));
        };
        if coords.len() != NAMES_LEN {
            return Err(Error::malformed(
                "a point data /XPTS entry must be an array of three numbers",
            ));
        }
        let mut point = [0.0_f64; NAMES_LEN];
        for (slot, coordinate) in point.iter_mut().zip(&coords) {
            *slot = parse_number(source, coordinate)?;
        }
        points.push(point);
    }
    Ok(points)
}

fn parse_point_data(source: &impl ObjectSource, dict: &Dictionary) -> Result<PointData> {
    match dict.get(b"Type") {
        None => {
            return Err(Error::malformed(
                "a point data dictionary is missing /Type /PtData",
            ));
        }
        Some(kind) => match source.resolve_shallow(Some(kind))? {
            Some(Object::Name(name)) if name.as_slice() == b"PtData" => {}
            _ => {
                return Err(Error::malformed(
                    "a point data dictionary /Type must be /PtData",
                ));
            }
        },
    }
    let subtype = match dict.get(b"Subtype") {
        None => None,
        Some(value) => match source.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => None,
            Some(Object::Name(bytes)) if bytes.as_slice() == b"Cloud" => {
                Some(String::from("Cloud"))
            }
            _ => {
                return Err(Error::malformed("a point data /Subtype must be /Cloud"));
            }
        },
    };
    let names = parse_names(source, dict)?;
    let xpts = parse_xpts(source, dict)?;
    let data = PointData {
        subtype,
        names,
        xpts,
    };
    validate_point_data(&data)?;
    Ok(data)
}

impl Document {
    /// Read page `page_index`'s viewport `viewport_index`'s `/PtData` point data
    /// dictionary (§12.9.1, Table 272).
    ///
    /// Returns `Ok(None)` when that viewport has no `/PtData` entry. A point
    /// data dictionary is interpreted only when its `/Type` is `/PtData`, its
    /// optional `/Subtype` is `/Cloud`, its `/Names` array names `LAT`, `LON`
    /// and `ALT` once each, and its `/XPTS` array holds finite three-number
    /// points (capped at [`MAX_POINT_DATA_POINTS`]). Out-of-range page or
    /// viewport indexes and an unrelated opaque `/PtData` dictionary are
    /// refused. The viewport's other fields are read through
    /// [`Document::page_viewports`], which enforces the page's viewport caps.
    pub fn page_viewport_point_data(
        &self,
        page_index: usize,
        viewport_index: usize,
    ) -> Result<Option<PointData>> {
        let viewports = self.page_viewports(page_index)?;
        let viewport = viewports
            .get(viewport_index)
            .ok_or_else(|| Error::malformed("viewport index is past the last viewport"))?;
        let Some(dict) = &viewport.pt_data else {
            return Ok(None);
        };
        parse_point_data(self, dict).map(Some)
    }
}
