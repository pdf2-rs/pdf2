//! Annotation `/Measure` authoring and reading bindings (§12.9, §12.10).

use pdf2::page_viewport::{MAX_PAGE_VIEWPORT_ENTRIES, page_viewport_entry_count};
use pdf2::{Dictionary, Geospatial, Measurement, Object, Rect, Viewport};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::advanced::values::{MAX_ARRAY_ENTRIES, js_to_pdf};
use super::advanced::{geospatial_arg, measurement_arg};
use super::failure;
use crate::PdfDocument;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn optional_string(value: Option<&str>) -> JsValue {
    value.map_or(JsValue::NULL, JsValue::from_str)
}

/// Turn a rectilinear measurement into the object shape `measurements` and
/// `annotationMeasure` return (`{subtype, scaleRatio?}`).
pub(crate) fn measurement_value(measurement: &Measurement) -> JsValue {
    let object = js_sys::Object::new();
    set(&object, "subtype", JsValue::from_str(&measurement.subtype));
    set(
        &object,
        "scaleRatio",
        optional_string(measurement.scale_ratio.as_deref()),
    );
    object.into()
}

/// Turn a geospatial measure into the object shape the `geospatial` and
/// `annotationGeospatial` getters return.
pub(crate) fn geospatial_value(geo: &Geospatial) -> JsValue {
    let object = js_sys::Object::new();
    let coordinate = |cs: &pdf2::CoordinateSystem| {
        let object = js_sys::Object::new();
        set(&object, "type", optional_string(cs.kind.as_deref()));
        let epsg = cs
            .epsg
            .map_or(JsValue::NULL, |value| JsValue::from_f64(value as f64));
        set(&object, "epsg", epsg);
        set(&object, "wkt", optional_string(cs.wkt.as_deref()));
        object
    };
    let numbers = |values: &[f64]| {
        let array = js_sys::Array::new();
        for value in values {
            array.push(&JsValue::from_f64(*value));
        }
        array
    };
    set(&object, "bounds", numbers(&geo.bounds).into());
    set(&object, "gcs", coordinate(&geo.gcs).into());
    let dcs = geo
        .dcs
        .as_ref()
        .map_or(JsValue::NULL, |cs| coordinate(cs).into());
    set(&object, "dcs", dcs);
    let pdu = js_sys::Array::new();
    for name in &geo.pdu {
        pdu.push(&JsValue::from_str(name));
    }
    set(&object, "pdu", pdu.into());
    set(&object, "gpts", numbers(&geo.gpts).into());
    set(&object, "lpts", numbers(&geo.lpts).into());
    let pcsm = geo
        .pcsm
        .as_ref()
        .map_or(JsValue::NULL, |values| numbers(values).into());
    set(&object, "pcsm", pcsm);
    object.into()
}

fn pdf_object_value(object: &Object, depth: usize) -> JsValue {
    if depth > 64 {
        return JsValue::NULL;
    }
    match object {
        Object::Null => JsValue::NULL,
        Object::Boolean(flag) => JsValue::from_bool(*flag),
        Object::Integer(value) => JsValue::from_f64(*value as f64),
        Object::Real(value) => JsValue::from_f64(*value),
        Object::String(text) => JsValue::from_str(&text.text_value()),
        Object::Name(name) => JsValue::from_str(&String::from_utf8_lossy(name)),
        Object::Array(items) => {
            let array = js_sys::Array::new();
            for item in items {
                array.push(&pdf_object_value(item, depth + 1));
            }
            array.into()
        }
        Object::Dictionary(dict) => dictionary_value(dict, depth + 1),
        Object::Stream(_) | Object::Reference(_) => JsValue::NULL,
    }
}

fn dictionary_value(dict: &Dictionary, depth: usize) -> JsValue {
    let object = js_sys::Object::new();
    for (key, value) in dict.iter() {
        let key = String::from_utf8_lossy(key);
        set(&object, &key, pdf_object_value(value, depth + 1));
    }
    object.into()
}

fn viewport_value(viewport: &Viewport) -> JsValue {
    let object = js_sys::Object::new();
    let bbox = js_sys::Array::new();
    for value in [
        viewport.bbox.x0,
        viewport.bbox.y0,
        viewport.bbox.x1,
        viewport.bbox.y1,
    ] {
        bbox.push(&JsValue::from_f64(value));
    }
    set(&object, "bbox", bbox.into());
    set(&object, "name", optional_string(viewport.name.as_deref()));
    set(
        &object,
        "measure",
        viewport
            .measure
            .as_ref()
            .map_or(JsValue::NULL, measurement_value),
    );
    set(
        &object,
        "geospatial",
        viewport
            .geospatial
            .as_ref()
            .map_or(JsValue::NULL, geospatial_value),
    );
    set(
        &object,
        "ptData",
        viewport
            .pt_data
            .as_ref()
            .map_or(JsValue::NULL, |dict| dictionary_value(dict, 0)),
    );
    object.into()
}

fn field(value: &JsValue, key: &str, path: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("{path}: reading `{key}`")))
}

fn nullable_string(value: &JsValue, key: &str, path: &str) -> Result<Option<String>, JsError> {
    let field = field(value, key, path)?;
    if field.is_undefined() || field.is_null() {
        return Ok(None);
    }
    field
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string or null")))
}

fn viewport_arg(value: &JsValue, path: &str) -> Result<Viewport, JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new(&format!("{path} must be an object")));
    }
    let object: js_sys::Object = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an object")))?;
    for key in js_sys::Object::keys(&object).iter() {
        let name = key.as_string().unwrap_or_default();
        if !matches!(
            name.as_str(),
            "bbox" | "name" | "measure" | "geospatial" | "ptData"
        ) {
            return Err(JsError::new(&format!("{path}: unknown field `{name}`")));
        }
    }
    let bbox_field = field(value, "bbox", path)?;
    if bbox_field.is_undefined() {
        return Err(JsError::new(&format!("{path}: missing `bbox`")));
    }
    let bbox_array: js_sys::Array = bbox_field
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path}: `bbox` must be four finite numbers")))?;
    if bbox_array.length() != 4 {
        return Err(JsError::new(&format!(
            "{path}: `bbox` must be four finite numbers"
        )));
    }
    let mut bbox_values = [0.0_f64; 4];
    for (index, slot) in bbox_values.iter_mut().enumerate() {
        *slot = bbox_array
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}: `bbox` must be four finite numbers")))?;
    }
    let bbox = Rect::new(
        bbox_values[0],
        bbox_values[1],
        bbox_values[2],
        bbox_values[3],
    );
    let name = nullable_string(value, "name", path)?;
    let measure_field = field(value, "measure", path)?;
    let measure = if measure_field.is_undefined() || measure_field.is_null() {
        None
    } else {
        measurement_arg(&measure_field)?
    };
    let geospatial_field = field(value, "geospatial", path)?;
    let geospatial = if geospatial_field.is_undefined() || geospatial_field.is_null() {
        None
    } else {
        geospatial_arg(&geospatial_field)?
    };
    let pt_data_field = field(value, "ptData", path)?;
    let pt_data = if pt_data_field.is_undefined() || pt_data_field.is_null() {
        None
    } else if !pt_data_field.is_object() || pt_data_field.is_array() {
        return Err(JsError::new(&format!(
            "{path}: `ptData` must be an object or null"
        )));
    } else {
        match js_to_pdf(&pt_data_field, 0, &format!("{path}: `ptData`"))? {
            Some(Object::Dictionary(dict)) => Some(dict),
            _ => {
                return Err(JsError::new(&format!(
                    "{path}: `ptData` must be an object or null"
                )));
            }
        }
    };
    Ok(Viewport {
        bbox,
        name,
        measure,
        geospatial,
        pt_data,
    })
}

pub(crate) fn page_viewports_arg(value: &JsValue) -> Result<Vec<Viewport>, JsError> {
    if !value.is_array() {
        return Err(JsError::new("viewports must be an array"));
    }
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("viewports must be an array"))?;
    let length = array.length() as usize;
    if length > MAX_ARRAY_ENTRIES {
        return Err(JsError::new(&format!(
            "viewports: too many entries ({length}, limit {MAX_ARRAY_ENTRIES})"
        )));
    }
    let mut viewports = Vec::with_capacity(length);
    let mut entries = 0usize;
    for index in 0..length {
        let viewport = viewport_arg(&array.get(index as u32), &format!("viewport {}", index + 1))?;
        entries = entries.saturating_add(page_viewport_entry_count(&viewport));
        if entries > MAX_PAGE_VIEWPORT_ENTRIES {
            return Err(JsError::new(&format!(
                "viewports: entries exceed {MAX_PAGE_VIEWPORT_ENTRIES}"
            )));
        }
        viewports.push(viewport);
    }
    Ok(viewports)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Page `index`'s `/VP` viewports as an array of
    /// `{bbox, name, measure, geospatial, ptData}` objects.
    ///
    /// `/PtData` is returned as an opaque JSON-compatible object. Throws on
    /// out-of-range pages and malformed viewport entries.
    #[wasm_bindgen(js_name = pageViewports)]
    pub fn page_viewports(&self, index: usize) -> Result<JsValue, JsError> {
        let viewports = self.document.page_viewports(index).map_err(failure)?;
        let array = js_sys::Array::new();
        for viewport in &viewports {
            array.push(&viewport_value(viewport));
        }
        Ok(array.into())
    }

    /// Replace page `index`'s `/VP` array and return the updated PDF bytes.
    ///
    /// `viewports` is an array of `{bbox, name?, measure?, geospatial?,
    /// ptData?}` objects matching `pageViewports`; an empty array clears
    /// `/VP`. Invalid bounds, unknown fields, malformed measures and
    /// out-of-range pages throw without changing the receiver.
    #[wasm_bindgen(js_name = setPageViewports)]
    pub fn set_page_viewports(
        &self,
        index: usize,
        viewports: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = page_viewports_arg(&viewports)?;
        let mut edit = self.editable()?;
        edit.set_page_viewports(index, &parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page `index`'s `/VP` array and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearPageViewports)]
    pub fn clear_page_viewports(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_viewports(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// One annotation's `/Measure` dictionary as `{subtype, scaleRatio?}`, or
    /// `null` when the annotation carries none.
    #[wasm_bindgen(js_name = annotationMeasure)]
    pub fn annotation_measure(
        &self,
        index: usize,
        annotation_index: usize,
    ) -> Result<JsValue, JsError> {
        let value = self
            .document
            .annotation_measure(index, annotation_index)
            .map_err(failure)?;
        Ok(value.as_ref().map_or(JsValue::NULL, measurement_value))
    }

    /// One annotation's `/GEO` measure dictionary, or `null` when absent or
    /// its subtype is not `/GEO`.
    #[wasm_bindgen(js_name = annotationGeospatial)]
    pub fn annotation_geospatial(
        &self,
        index: usize,
        annotation_index: usize,
    ) -> Result<JsValue, JsError> {
        let value = self
            .document
            .annotation_geospatial(index, annotation_index)
            .map_err(failure)?;
        Ok(value.as_ref().map_or(JsValue::NULL, geospatial_value))
    }

    /// Set or clear one annotation's rectilinear `/Measure` dictionary and
    /// return the updated PDF bytes.
    ///
    /// `measurement` is `{subtype, scaleRatio?}` matching `annotationMeasure`,
    /// or `null` to clear the annotation's `/Measure` of either kind. The
    /// page's own `/Measure` and unrelated annotation entries are preserved.
    #[wasm_bindgen(js_name = setAnnotationMeasure)]
    pub fn set_annotation_measure(
        &self,
        index: usize,
        annotation_index: usize,
        measurement: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let measurement = measurement_arg(&measurement)?;
        let mut edit = self.editable()?;
        edit.set_page_annotation_measure(index, annotation_index, measurement.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one annotation's `/Measure` dictionary and return the updated
    /// PDF bytes.
    #[wasm_bindgen(js_name = clearAnnotationMeasure)]
    pub fn clear_annotation_measure(
        &self,
        index: usize,
        annotation_index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_annotation_measure(index, annotation_index)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's geospatial `/Measure` dictionary and
    /// return the updated PDF bytes.
    ///
    /// `geospatial` matches `annotationGeospatial`; `null` clears a `/GEO`
    /// measure only, leaving a rectilinear annotation measure and the page's
    /// own `/Measure` untouched.
    #[wasm_bindgen(js_name = setAnnotationGeospatial)]
    pub fn set_annotation_geospatial(
        &self,
        index: usize,
        annotation_index: usize,
        geospatial: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let geospatial = geospatial_arg(&geospatial)?;
        let mut edit = self.editable()?;
        edit.set_page_annotation_geospatial(index, annotation_index, geospatial.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }
}
