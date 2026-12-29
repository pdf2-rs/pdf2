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

pub(crate) fn measurement_object(measurement: &Measurement) -> Result<Object> {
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

pub(crate) fn geospatial_object(geospatial: &Geospatial) -> Result<Object> {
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

/// Resolve one annotation dictionary and require that it is an annotation:
/// a dictionary with `/Type /Annot` when `/Type` is stated and a `/Subtype`
/// name. All measure authoring validates the target through this helper
/// before changing anything.
fn annotation_measure_target(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<Dictionary> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items
        .get(annotation_index)
        .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
    let Some(Object::Dictionary(dictionary)) = edit.resolve_shallow(Some(entry))? else {
        return Err(Error::malformed("annotation is not a dictionary"));
    };
    if let Some(kind) = dictionary.get(b"Type")
        && let Some(Object::Name(name)) = edit.resolve_shallow(Some(kind))?
        && name != b"Annot"
    {
        return Err(Error::malformed("the target is not an annotation"));
    }
    let subtype = match dictionary.get(b"Subtype") {
        Some(value) => edit.resolve_shallow(Some(value))?,
        None => None,
    };
    if !matches!(subtype, Some(Object::Name(_))) {
        return Err(Error::malformed("the target is not an annotation"));
    }
    Ok(dictionary)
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

    /// Set or clear one annotation's rectilinear `/Measure` dictionary
    /// (§12.9).
    ///
    /// `Some` writes `/Type /Measure`, the measurement's `/Subtype` name and,
    /// when present, its `/R` scale-ratio text string using the page
    /// builder; the target must be an annotation dictionary and a `/GEO`
    /// subtype is refused here (use
    /// [`set_page_annotation_geospatial`](Self::set_page_annotation_geospatial)).
    /// `None` clears the annotation's `/Measure` dictionary of either kind.
    /// The page's own `/Measure` and unrelated annotation entries are
    /// preserved; validation happens before the overlay changes.
    pub fn set_page_annotation_measure(
        &mut self,
        index: usize,
        annotation_index: usize,
        measurement: Option<&Measurement>,
    ) -> Result<()> {
        match measurement {
            Some(value) => {
                annotation_measure_target(self, index, annotation_index)?;
                if value.subtype == "GEO" {
                    return Err(Error::malformed(
                        "a rectilinear annotation /Measure must not use the /GEO subtype",
                    ));
                }
                let object = measurement_object(value)?;
                self.update_annotation(index, annotation_index, move |dict| {
                    dict.insert("Measure", object);
                })
            }
            None => self.clear_page_annotation_measure(index, annotation_index),
        }
    }

    /// Set or clear one annotation's geospatial `/Measure` dictionary
    /// (§12.10).
    ///
    /// `Some` writes `/Type /Measure`, `/Subtype /GEO` and the modeled
    /// entries using the page builder; the target must be an annotation
    /// dictionary. `None` clears the annotation's `/Measure` only when its
    /// subtype is `/GEO`, leaving a rectilinear annotation measure and every
    /// page measure untouched. Validation happens before the overlay changes.
    pub fn set_page_annotation_geospatial(
        &mut self,
        index: usize,
        annotation_index: usize,
        geospatial: Option<&Geospatial>,
    ) -> Result<()> {
        match geospatial {
            Some(value) => {
                annotation_measure_target(self, index, annotation_index)?;
                let object = geospatial_object(value)?;
                self.update_annotation(index, annotation_index, move |dict| {
                    dict.insert("Measure", object);
                })
            }
            None => self.clear_annotation_geospatial(index, annotation_index),
        }
    }

    /// Remove one annotation's `/Measure` dictionary of either kind (§12.9,
    /// §12.10).
    ///
    /// The annotation object and its unrelated keys are preserved, as is the
    /// page's own `/Measure`; a target that is not an annotation is refused.
    pub fn clear_page_annotation_measure(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        let dictionary = annotation_measure_target(self, index, annotation_index)?;
        if dictionary.get(b"Measure").is_none() {
            return Ok(());
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.remove(b"Measure");
        })
    }

    fn clear_annotation_geospatial(&mut self, index: usize, annotation_index: usize) -> Result<()> {
        let dictionary = annotation_measure_target(self, index, annotation_index)?;
        let is_geospatial = match dictionary.get(b"Measure") {
            Some(measure) => match self.resolve_shallow(Some(measure))? {
                Some(Object::Dictionary(measure)) => match measure.get(b"Subtype") {
                    Some(subtype) => self
                        .resolve_shallow(Some(subtype))?
                        .and_then(|value| value.as_name().map(|name| name == b"GEO"))
                        .unwrap_or(false),
                    None => false,
                },
                _ => false,
            },
            None => false,
        };
        if !is_geospatial {
            return Ok(());
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.remove(b"Measure");
        })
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
