//! Page `/Measure` authoring for rectilinear and geospatial measurements.

use alloc::vec::Vec;

use super::authoring_text::{name_object, text_object};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::geospatial::{CoordinateSystem, Geospatial};
use crate::measure::Measurement;
use crate::object::{Dictionary, Object};

/// Ceiling on numbers in a geospatial array and entries in a dictionary,
/// matching the reader's limits (§12.10).
const MAX_ENTRIES: usize = 4096;

fn measurement_object(measurement: &Measurement) -> Result<Object> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Measure"));
    dict.insert(
        "Subtype",
        name_object(
            &measurement.subtype,
            "a measurement /Subtype must not be empty",
        )?,
    );
    if let Some(ratio) = &measurement.scale_ratio {
        dict.insert("R", text_object(ratio)?);
    }
    Ok(Object::Dictionary(dict))
}

fn number_array_object(values: &[f64]) -> Result<Object> {
    if values.len() > MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "geospatial array entries",
            limit: MAX_ENTRIES,
        });
    }
    let mut items = Vec::with_capacity(values.len());
    for &value in values {
        if !value.is_finite() {
            return Err(Error::malformed(
                "geospatial measure numbers must be finite",
            ));
        }
        items.push(Object::Real(value));
    }
    Ok(Object::Array(items))
}

fn coordinate_system_object(system: &CoordinateSystem) -> Result<Object> {
    let mut dict = Dictionary::new();
    if let Some(kind) = &system.kind {
        dict.insert(
            "Type",
            name_object(kind, "a coordinate system /Type must not be empty")?,
        );
    }
    if let Some(epsg) = system.epsg {
        dict.insert("EPSG", Object::Integer(epsg));
    }
    if let Some(wkt) = &system.wkt {
        dict.insert("WKT", text_object(wkt)?);
    }
    Ok(Object::Dictionary(dict))
}

fn geospatial_object(geospatial: &Geospatial) -> Result<Object> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Measure"));
    dict.insert("Subtype", Object::name("GEO"));
    if !geospatial.bounds.is_empty() {
        dict.insert("Bounds", number_array_object(&geospatial.bounds)?);
    }
    dict.insert("GCS", coordinate_system_object(&geospatial.gcs)?);
    if let Some(dcs) = &geospatial.dcs {
        dict.insert("DCS", coordinate_system_object(dcs)?);
    }
    if !geospatial.pdu.is_empty() {
        if geospatial.pdu.len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "geospatial /PDU entries",
                limit: MAX_ENTRIES,
            });
        }
        let mut items = Vec::with_capacity(geospatial.pdu.len());
        for name in &geospatial.pdu {
            items.push(name_object(
                name,
                "a geospatial /PDU entry must be a non-empty name",
            )?);
        }
        dict.insert("PDU", Object::Array(items));
    }
    dict.insert("GPTS", number_array_object(&geospatial.gpts)?);
    if !geospatial.lpts.is_empty() {
        dict.insert("LPTS", number_array_object(&geospatial.lpts)?);
    }
    if let Some(matrix) = &geospatial.pcsm {
        if matrix.len() != 12 {
            return Err(Error::malformed(
                "a geospatial /PCSM matrix must have 12 numbers",
            ));
        }
        dict.insert("PCSM", number_array_object(matrix)?);
    }
    Ok(Object::Dictionary(dict))
}

impl MutableDocument {
    /// Set or clear a page's rectilinear `/Measure` dictionary (§12.9).
    ///
    /// `Some` writes `/Type /Measure`, the item's `/Subtype` name and, when
    /// present, its `/R` scale-ratio text string. `None` clears the page's
    /// `/Measure`; annotation measures and every unrelated page entry are
    /// preserved. Inputs are validated before the overlay is changed, so a
    /// refused value leaves the edit untouched.
    pub fn set_page_measurement(
        &mut self,
        index: usize,
        measurement: Option<&Measurement>,
    ) -> Result<()> {
        match measurement {
            Some(value) => {
                let object = measurement_object(value)?;
                let (page_id, mut page) = self.editable_page(index)?;
                page.insert("Measure", object);
                self.set_object(page_id, Object::Dictionary(page));
                Ok(())
            }
            None => self.clear_page_measurement(index),
        }
    }

    /// Remove a page's `/Measure` dictionary (rectilinear or geospatial).
    pub fn clear_page_measurement(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"Measure").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }

    /// Set or clear a page's geospatial `/Measure` dictionary (§12.10).
    ///
    /// `Some` writes `/Type /Measure`, `/Subtype /GEO`, and the modeled
    /// `/Bounds`, `/GCS`, `/DCS`, `/PDU`, `/GPTS`, `/LPTS` and `/PCSM`
    /// entries; absent optional fields are omitted. Arrays are capped at 4096
    /// entries, numbers must be finite, and `/PCSM` must hold 12 numbers.
    /// `None` clears the page's `/Measure` only when its subtype is `/GEO`,
    /// leaving a rectilinear measure and annotation measures untouched.
    /// Validation happens before any edit is recorded.
    pub fn set_page_geospatial(
        &mut self,
        index: usize,
        geospatial: Option<&Geospatial>,
    ) -> Result<()> {
        match geospatial {
            Some(value) => {
                let object = geospatial_object(value)?;
                let (page_id, mut page) = self.editable_page(index)?;
                page.insert("Measure", object);
                self.set_object(page_id, Object::Dictionary(page));
                Ok(())
            }
            None => self.clear_page_geospatial(index),
        }
    }

    /// Remove a page's geospatial `/Measure` dictionary, preserving any
    /// other `/Measure` subtype.
    pub fn clear_page_geospatial(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        let Some(measure) = page.get(b"Measure") else {
            return Ok(());
        };
        let is_geospatial = match self.resolve(Some(measure))? {
            Some(Object::Dictionary(dict)) => match dict.get(b"Subtype") {
                Some(subtype) => self
                    .resolve(Some(subtype))?
                    .and_then(|value| value.as_name().map(|name| name == b"GEO"))
                    .unwrap_or(false),
                None => false,
            },
            _ => false,
        };
        if !is_geospatial {
            return Ok(());
        }
        page.remove(b"Measure");
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }
}
