//! Annotation `/Measure` authoring and reading bindings (§12.9, §12.10).

use pdf2::{Geospatial, Measurement};
use wasm_bindgen::prelude::*;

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

#[wasm_bindgen]
impl PdfDocument {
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
