//! Geospatial measure dictionaries (§12.10).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// A coordinate system dictionary inside a geospatial measure (§12.10.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinateSystem {
    /// `/Type` name (`GEOGCS` or `PROJCS`), when stated.
    pub kind: Option<String>,
    /// `/EPSG` numeric code, when stated.
    pub epsg: Option<i64>,
    /// `/WKT` Well Known Text description, when stated.
    pub wkt: Option<String>,
}

/// The `/Measure` geospatial dictionary of a page (§12.10.2).
#[derive(Debug, Clone, PartialEq)]
pub struct Geospatial {
    /// `/Bounds` unit-square bounding polygon, empty when absent.
    pub bounds: Vec<f64>,
    /// Required `/GCS` geographic or projected coordinate system.
    pub gcs: CoordinateSystem,
    /// Optional `/DCS` display coordinate system.
    pub dcs: Option<CoordinateSystem>,
    /// Optional `/PDU` preferred display units (linear, area, angular).
    pub pdu: Vec<String>,
    /// Required `/GPTS` points in geographic or projected space.
    pub gpts: Vec<f64>,
    /// Optional `/LPTS` points in the unit square.
    pub lpts: Vec<f64>,
    /// Optional `/PCSM` 12-element transformation matrix.
    pub pcsm: Option<Vec<f64>>,
}

const MAX_ENTRIES: usize = 4096;

impl Document {
    /// Read a page's geospatial measure dictionary.
    ///
    /// Returns `None` when the page has no `/Measure` or its subtype is not
    /// `/GEO`. A malformed required `/GCS`, `/GPTS` or oversized array is an
    /// error rather than a partially filled value.
    pub fn geospatial(&self, page_index: usize) -> Result<Option<Geospatial>> {
        let Some(page_id) = self.with_pages(|pages| pages.get(page_index).map(|page| page.id))?
        else {
            return Err(Error::Malformed {
                what: "page index is past the last page",
                offset: None,
            });
        };
        let Some(id) = page_id else {
            return Ok(None);
        };
        let Object::Dictionary(dict) = self.get_object(id)? else {
            return Ok(None);
        };
        let Some(measure) = dict.get(b"Measure") else {
            return Ok(None);
        };
        self.parse_geospatial(measure)
    }

    /// Read one annotation's geospatial `/Measure` dictionary (§12.10).
    ///
    /// Returns `None` when the annotation carries no `/Measure` or its subtype
    /// is not `/GEO`. A malformed required `/GCS`, `/GPTS` or oversized array
    /// is an error, and so is an index or target that is not an annotation.
    pub fn annotation_geospatial(
        &self,
        page_index: usize,
        annotation_index: usize,
    ) -> Result<Option<Geospatial>> {
        let dictionary = self.annotation_dictionary_at(page_index, annotation_index)?;
        let Some(measure) = dictionary.get(b"Measure") else {
            return Ok(None);
        };
        self.parse_geospatial(measure)
    }

    pub(crate) fn parse_geospatial(&self, value: &Object) -> Result<Option<Geospatial>> {
        let Some(Object::Dictionary(measure)) = self.resolve_shallow(Some(value))? else {
            return Ok(None);
        };
        if measure.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a geospatial /Measure dictionary's entries",
                limit: MAX_ENTRIES,
            });
        }
        let subtype = match measure.get(b"Subtype") {
            Some(value) => self
                .resolve_shallow(Some(value))?
                .and_then(|value| value.as_name().map(<[u8]>::to_vec))
                .unwrap_or_default(),
            None => Vec::new(),
        };
        if subtype != b"GEO" {
            return Ok(None);
        }
        let gcs_value = measure.get(b"GCS").ok_or(Error::Malformed {
            what: "a geospatial measure dictionary requires /GCS",
            offset: None,
        })?;
        let gcs = self.coordinate_system(gcs_value)?;
        let dcs = match measure.get(b"DCS") {
            Some(value) => Some(self.coordinate_system(value)?),
            None => None,
        };
        let bounds = self
            .number_array(measure.get(b"Bounds"))?
            .unwrap_or_default();
        let gpts = self
            .number_array(measure.get(b"GPTS"))?
            .ok_or(Error::Malformed {
                what: "a geospatial measure dictionary requires /GPTS",
                offset: None,
            })?;
        let lpts = self.number_array(measure.get(b"LPTS"))?.unwrap_or_default();
        let pcsm = self.number_array(measure.get(b"PCSM"))?;
        if let Some(matrix) = &pcsm
            && matrix.len() != 12
        {
            return Err(Error::Malformed {
                what: "a geospatial /PCSM matrix must have 12 numbers",
                offset: None,
            });
        }
        let pdu = match measure.get(b"PDU") {
            Some(value) => self.name_strings(value)?,
            None => Vec::new(),
        };
        Ok(Some(Geospatial {
            bounds,
            gcs,
            dcs,
            pdu,
            gpts,
            lpts,
            pcsm,
        }))
    }

    fn coordinate_system(&self, value: &Object) -> Result<CoordinateSystem> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::Malformed {
                what: "a geospatial coordinate system must be a dictionary",
                offset: None,
            });
        };
        if dict.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a geospatial coordinate system dictionary's entries",
                limit: MAX_ENTRIES,
            });
        }
        let kind = self.text(dict.get(b"Type"))?;
        let epsg = match dict.get(b"EPSG") {
            Some(value) => self
                .resolve_shallow(Some(value))?
                .and_then(|value| value.as_integer()),
            None => None,
        };
        let wkt = self.text(dict.get(b"WKT"))?;
        Ok(CoordinateSystem { kind, epsg, wkt })
    }

    fn text(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        Ok(match self.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => Some(crate::caps::text(&string)?),
            Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
            _ => None,
        })
    }

    fn number_array(&self, value: Option<&Object>) -> Result<Option<Vec<f64>>> {
        let Some(value) = value else {
            return Ok(None);
        };
        // Check a direct array's length before `resolve` descends into it:
        // resolving clones every referenced object, so a small crafted array
        // repeating a reference to a large object could otherwise allocate its
        // size thousands of times before the ceiling below is reached.
        if let Object::Array(items) = value
            && items.len() > MAX_ENTRIES
        {
            return Err(Error::TooMany {
                what: "geospatial array entries",
                limit: MAX_ENTRIES,
            });
        }
        let Some(Object::Array(items)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::Malformed {
                what: "a geospatial number array must be an array",
                offset: None,
            });
        };
        if items.len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "geospatial array entries",
                limit: MAX_ENTRIES,
            });
        }
        let mut out = Vec::with_capacity(items.len());
        for item in &items {
            let resolved = self.resolve_shallow(Some(item))?;
            let number = match resolved {
                Some(Object::Integer(value)) => value as f64,
                Some(Object::Real(value)) => value,
                _ => {
                    return Err(Error::Malformed {
                        what: "a geospatial array must contain only numbers",
                        offset: None,
                    });
                }
            };
            out.push(number);
        }
        Ok(Some(out))
    }

    fn name_strings(&self, value: &Object) -> Result<Vec<String>> {
        // Same pre-resolution ceiling as `number_array`.
        if let Object::Array(items) = value
            && items.len() > MAX_ENTRIES
        {
            return Err(Error::TooMany {
                what: "geospatial /PDU entries",
                limit: MAX_ENTRIES,
            });
        }
        let Some(Object::Array(items)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::Malformed {
                what: "geospatial /PDU must be an array of names",
                offset: None,
            });
        };
        if items.len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "geospatial /PDU entries",
                limit: MAX_ENTRIES,
            });
        }
        let mut out = Vec::with_capacity(items.len());
        for item in &items {
            let name = match self.resolve_shallow(Some(item))? {
                Some(Object::Name(name)) => crate::caps::bytes(&name)?,
                _ => {
                    return Err(Error::Malformed {
                        what: "geospatial /PDU entries must be names",
                        offset: None,
                    });
                }
            };
            out.push(name);
        }
        Ok(out)
    }
}
