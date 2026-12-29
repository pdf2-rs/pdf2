//! Authoring parity for choices, form appearances, outlines and PDF 2.0
//! metadata.
//!
//! Like the other editing modules, every method re-opens the receiver's bytes,
//! applies one [`pdf2::MutableDocument`] change and returns the complete
//! incrementally updated PDF as a `Uint8Array`. Metadata arguments use the
//! object shapes the matching getters return where practical.

use pdf2::{CoordinateSystem, DocumentRequirement, Geospatial, Measurement, Object};
use wasm_bindgen::prelude::*;

use super::failure;
use crate::PdfDocument;

pub(crate) mod outline;
pub(crate) mod piece;
pub(crate) mod values;

use values::{
    MAX_ARRAY_ENTRIES, array_len, field, numbers_array, numbers_field, optional_text,
    require_object, required_text, strings_field,
};

/// Parse `setChoice`'s string-or-array selection.
fn choice_values(value: &JsValue) -> Result<Vec<String>, JsError> {
    if let Some(text) = value.as_string() {
        return Ok(vec![text]);
    }
    if value.is_array() {
        let array: js_sys::Array = value
            .clone()
            .dyn_into()
            .map_err(|_| JsError::new("`values` must be a string or an array of strings"))?;
        let length = array_len(&array, "`values`", MAX_ARRAY_ENTRIES)?;
        let mut values = Vec::with_capacity(length);
        for index in 0..length {
            let text = array.get(index as u32).as_string().ok_or_else(|| {
                JsError::new(&format!("choice value {} must be a string", index + 1))
            })?;
            values.push(text);
        }
        return Ok(values);
    }
    Err(JsError::new(
        "`values` must be a string or an array of strings",
    ))
}

/// Parse a rectilinear `/Measure` object (`{subtype, scaleRatio?}`).
pub(crate) fn measurement_arg(value: &JsValue) -> Result<Option<Measurement>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    require_object(value, "measurement")?;
    let subtype = required_text(value, "subtype", "measurement")?;
    let scale_ratio = optional_text(value, "scaleRatio", "measurement")?;
    Ok(Some(Measurement {
        subtype,
        scale_ratio,
    }))
}

fn coordinate_system_arg(value: &JsValue, path: &str) -> Result<CoordinateSystem, JsError> {
    require_object(value, path)?;
    let kind = optional_text(value, "type", path)?;
    let epsg_field = field(value, "epsg")?;
    let epsg = if epsg_field.is_undefined() || epsg_field.is_null() {
        None
    } else {
        let number = epsg_field
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}: `epsg` must be an integer or null")))?;
        if number.fract() != 0.0 || number < i64::MIN as f64 || number >= i64::MAX as f64 {
            return Err(JsError::new(&format!(
                "{path}: `epsg` must be an integer or null"
            )));
        }
        Some(number as i64)
    };
    let wkt = optional_text(value, "wkt", path)?;
    Ok(CoordinateSystem { kind, epsg, wkt })
}

/// Parse a geospatial `/GEO` object (`{bounds, gcs, dcs?, pdu, gpts, lpts, pcsm?}`).
pub(crate) fn geospatial_arg(value: &JsValue) -> Result<Option<Geospatial>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    require_object(value, "geospatial")?;
    let gcs_field = field(value, "gcs")?;
    if gcs_field.is_undefined() || gcs_field.is_null() {
        return Err(JsError::new("geospatial: missing `gcs`"));
    }
    let gcs = coordinate_system_arg(&gcs_field, "geospatial.gcs")?;
    let dcs_field = field(value, "dcs")?;
    let dcs = if dcs_field.is_undefined() || dcs_field.is_null() {
        None
    } else {
        Some(coordinate_system_arg(&dcs_field, "geospatial.dcs")?)
    };
    let bounds = numbers_field(value, "bounds", "geospatial")?;
    let pdu = strings_field(value, "pdu", "geospatial")?;
    let gpts = numbers_field(value, "gpts", "geospatial")?;
    let lpts = numbers_field(value, "lpts", "geospatial")?;
    let pcsm_field = field(value, "pcsm")?;
    let pcsm = if pcsm_field.is_undefined() || pcsm_field.is_null() {
        None
    } else {
        let numbers = numbers_array(&pcsm_field, "geospatial: `pcsm`")?;
        if numbers.len() != 12 {
            return Err(JsError::new("geospatial: `pcsm` must have 12 numbers"));
        }
        Some(numbers)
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

/// Parse the catalog `/Requirements` array (`[{requirementType?, subtype, version?, info?}]`).
pub(crate) fn requirements_arg(value: &JsValue) -> Result<Vec<DocumentRequirement>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("requirements must be an array of objects"))?;
    let length = array_len(&array, "requirements", MAX_ARRAY_ENTRIES)?;
    let mut requirements = Vec::with_capacity(length);
    for index in 0..length {
        let path = format!("requirement {}", index + 1);
        let item = array.get(index as u32);
        require_object(&item, &path)?;
        requirements.push(DocumentRequirement {
            requirement_type: optional_text(&item, "requirementType", &path)?,
            subtype: required_text(&item, "subtype", &path)?,
            version: optional_text(&item, "version", &path)?,
            info: optional_text(&item, "info", &path)?,
        });
    }
    Ok(requirements)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Select one or more options of a choice field and return the updated PDF
    /// bytes.
    ///
    /// `values` is a single string or an array of strings naming each option's
    /// export value or display string; more than one selection requires the
    /// field's multi-select flag. `needAppearances` overrides the
    /// `/AcroForm /NeedAppearances` hand-off after the library regenerates the
    /// widget appearance (`true` requests the viewer generate it, `false`
    /// clears the flag, omitted leaves the library's choice).
    #[wasm_bindgen(js_name = setChoice)]
    pub fn set_choice(
        &self,
        field: &str,
        values: JsValue,
        need_appearances: Option<bool>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let selected = choice_values(&values)?;
        let refs: Vec<&str> = selected.iter().map(String::as_str).collect();
        let mut edit = self.editable()?;
        edit.set_choice(field, &refs).map_err(failure)?;
        if let Some(need) = need_appearances {
            edit.set_form_need_appearances(need).map_err(failure)?;
        }
        Self::saved(&edit)
    }

    /// Regenerate the `/AP /N` appearances of every text and choice field from
    /// each field's current value and return the updated PDF bytes.
    #[wasm_bindgen(js_name = regenerateFormAppearances)]
    pub fn regenerate_form_appearances(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.regenerate_form_appearances().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the document outline with `entries` and return the updated PDF
    /// bytes.
    ///
    /// `entries` is an array of bookmark objects matching the CLI
    /// `set-outlines` JSON schema: `title` (required), optional `destination`
    /// with one-based `page` and a `view` (`fit`, `fit-h`, `fit-v`, `fit-r` or
    /// `xyz`) plus its coordinates or `rect`, optional `open`, `bold`,
    /// `italic`, `colour` (`[r, g, b]` in `0..=1`) and `children`. A flat
    /// one-based `page` is accepted as a shorthand for a `/Fit` destination.
    /// An empty array clears `/Outlines`.
    #[wasm_bindgen(js_name = setOutlines)]
    pub fn set_outlines(&self, entries: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = outline::entries_arg(&entries)?;
        let mut edit = self.editable()?;
        edit.set_outlines_styled(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog's `/Outlines` tree and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearOutlines)]
    pub fn clear_outlines(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_outlines().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the catalog's named destinations and return the updated bytes.
    ///
    /// `entries` is an array of `{name, destination}` or `{name, page}`
    /// objects following the same one-based destination schema as
    /// `setOutlines`; an empty array clears named destinations. Empty or
    /// duplicate names, out-of-range pages and malformed destinations throw
    /// and leave the receiver unchanged.
    #[wasm_bindgen(js_name = setNamedDestinations)]
    pub fn set_named_destinations(&self, entries: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = outline::named_destinations_arg(&entries)?;
        let mut edit = self.editable()?;
        edit.set_named_destinations(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's rectilinear `/Measure` dictionary and return the updated
    /// PDF bytes.
    ///
    /// `measurement` is `{subtype, scaleRatio?}` matching the `measurements`
    /// getter, or `null` to clear the page measure. Annotation measures are
    /// preserved.
    #[wasm_bindgen(js_name = setPageMeasurement)]
    pub fn set_page_measurement(
        &self,
        index: usize,
        measurement: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let measurement = measurement_arg(&measurement)?;
        let mut edit = self.editable()?;
        edit.set_page_measurement(index, measurement.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove a page's `/Measure` dictionary and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearPageMeasurement)]
    pub fn clear_page_measurement(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_measurement(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's geospatial `/Measure` dictionary and return the updated PDF
    /// bytes.
    ///
    /// `geospatial` matches the `geospatial` getter: `{gcs, dcs?, bounds?, pdu?,
    /// gpts?, lpts?, pcsm?}` where a coordinate system is `{type?, epsg?, wkt?}`
    /// and `pcsm` has 12 numbers. `null` clears a `/GEO` measure only.
    #[wasm_bindgen(js_name = setPageGeospatial)]
    pub fn set_page_geospatial(
        &self,
        index: usize,
        geospatial: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let geospatial = geospatial_arg(&geospatial)?;
        let mut edit = self.editable()?;
        edit.set_page_geospatial(index, geospatial.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove a page's geospatial `/Measure` dictionary and return the updated
    /// PDF bytes.
    #[wasm_bindgen(js_name = clearPageGeospatial)]
    pub fn clear_page_geospatial(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_geospatial(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the catalog's `/Requirements` array and return the updated PDF
    /// bytes.
    ///
    /// `requirements` is an array of `{requirementType?, subtype, version?,
    /// info?}` objects matching the `requirements` getter; an empty array
    /// clears the entry.
    #[wasm_bindgen(js_name = setRequirements)]
    pub fn set_requirements(&self, requirements: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = requirements_arg(&requirements)?;
        let mut edit = self.editable()?;
        edit.set_requirements(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog's `/Requirements` entry and return the updated PDF
    /// bytes.
    #[wasm_bindgen(js_name = clearRequirements)]
    pub fn clear_requirements(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_requirements().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set one application entry in a page's `/PieceInfo` dictionary and return
    /// the updated PDF bytes.
    ///
    /// `data` is `{lastModified?, private?}` (a PDF date string and any
    /// JSON-compatible value or `Uint8Array` for `/Private`), or any other
    /// value stored directly as `/Private`. `null` clears both fields while
    /// keeping the application entry; other application entries are preserved.
    #[wasm_bindgen(js_name = setPagePiece)]
    pub fn set_page_piece(
        &self,
        index: usize,
        application: &str,
        data: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let (last_modified, private) = piece::data_arg(&data)?;
        let mut edit = self.editable()?;
        edit.set_page_piece(index, application, last_modified.as_ref(), private)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one application entry from a page's `/PieceInfo` dictionary and
    /// return the updated PDF bytes, preserving every other entry.
    #[wasm_bindgen(js_name = clearPagePiece)]
    pub fn clear_page_piece(
        &self,
        index: usize,
        application: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let name = application.as_bytes();
        if name.is_empty() || name.contains(&0) {
            return Err(JsError::new(
                "a /PieceInfo application name must not be empty",
            ));
        }
        if name.len() > 4096 {
            return Err(JsError::new(
                "a /PieceInfo application name is longer than 4096 bytes",
            ));
        }
        let mut edit = self.editable()?;
        let page = edit.page(index).map_err(failure)?;
        let page_id = page
            .id
            .ok_or_else(|| JsError::new("a direct page has no object to edit"))?;
        let mut page_dict = edit
            .get_object(page_id)
            .map_err(failure)?
            .as_dict()
            .cloned()
            .ok_or_else(|| JsError::new("the page object is not a dictionary"))?;
        let Some(piece_info) = page_dict.get(b"PieceInfo").cloned() else {
            return Self::saved(&edit);
        };
        let mut pieces = match piece::resolve(&edit, &piece_info)? {
            Object::Dictionary(pieces) => pieces,
            Object::Null => return Self::saved(&edit),
            _ => return Err(JsError::new("/PieceInfo must be a dictionary")),
        };
        if pieces.entries().len() > 4096 {
            return Err(JsError::new("/PieceInfo entries exceed the 4096 limit"));
        }
        if pieces.remove(name).is_some() {
            if pieces.entries().is_empty() {
                page_dict.remove(b"PieceInfo");
            } else {
                page_dict.insert("PieceInfo", Object::Dictionary(pieces));
            }
            edit.set_object(page_id, Object::Dictionary(page_dict));
        }
        Self::saved(&edit)
    }
}
