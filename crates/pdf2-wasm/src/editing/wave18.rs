//! Wave 18 editing bindings: path annotations, cross-document page import,
//! catalog version authoring and annotation geometry reads.

use super::failure;
use crate::PdfDocument;
use pdf2::Document as Pdf2Document;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

fn color_arg(value: &JsValue, name: &str) -> Result<[f64; 3], JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("`{name}` must be [r, g, b]")))?;
    if array.length() != 3 {
        return Err(JsError::new(&format!(
            "`{name}` needs three colour components"
        )));
    }
    let mut color = [0.0; 3];
    for (index, slot) in color.iter_mut().enumerate() {
        *slot = array
            .get(index as u32)
            .as_f64()
            .ok_or_else(|| JsError::new(&format!("`{name}` components must be numbers")))?;
    }
    Ok(color)
}

fn optional_color(value: &JsValue, name: &str) -> Result<Option<[f64; 3]>, JsError> {
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    Ok(Some(color_arg(value, name)?))
}

fn point(value: &JsValue, name: &str) -> Result<(f64, f64), JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("`{name}` entries must be [x, y]")))?;
    if array.length() != 2 {
        return Err(JsError::new(&format!("`{name}` needs two coordinates")));
    }
    let x = array
        .get(0)
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| JsError::new(&format!("`{name}` x must be a finite number")))?;
    let y = array
        .get(1)
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| JsError::new(&format!("`{name}` y must be a finite number")))?;
    Ok((x, y))
}

fn points(value: &JsValue, name: &str) -> Result<Vec<(f64, f64)>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("`{name}` must be an array of [x, y] points")))?;
    if array.length() as usize > 4096 {
        return Err(JsError::new(
            "annotation points exceed the 4096-point limit",
        ));
    }
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        out.push(point(&array.get(index), name)?);
    }
    Ok(out)
}

fn strokes(value: &JsValue) -> Result<Vec<Vec<(f64, f64)>>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("`strokes` must be an array of point arrays"))?;
    if array.length() as usize > 4096 {
        return Err(JsError::new("ink strokes exceed the 4096-point limit"));
    }
    let mut out = Vec::with_capacity(array.length() as usize);
    let mut total = 0_usize;
    for index in 0..array.length() {
        let stroke = points(&array.get(index), "strokes")?;
        total += stroke.len();
        out.push(stroke);
    }
    if total > 4096 {
        return Err(JsError::new("ink strokes exceed the 4096-point limit"));
    }
    Ok(out)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Append a copy of page `index` (zero-based) from `source` (PDF bytes, with
    /// optional `password`) and return the incrementally updated PDF bytes.
    #[wasm_bindgen(js_name = importPage)]
    pub fn import_page(
        &self,
        source: &[u8],
        index: usize,
        password: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let password = password.unwrap_or_default();
        let source = Pdf2Document::open_with_password(source.to_vec(), password.as_bytes())
            .map_err(failure)?;
        let mut edit = self.editable()?;
        edit.import_page(&source, index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add an `/Ink` annotation from `strokes` (an array of `[x, y]` point
    /// arrays) in `color` at `width`, and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addInkAnnotation)]
    pub fn add_ink_annotation(
        &self,
        index: usize,
        strokes_value: JsValue,
        color: JsValue,
        width: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_ink_annotation(
            index,
            &strokes(&strokes_value)?,
            color_arg(&color, "color")?,
            width,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Polygon` annotation over `vertices` (`[x, y]` pairs), stroked in
    /// `stroke` and optionally filled with `fill`, and return the updated bytes.
    #[wasm_bindgen(js_name = addPolygonAnnotation)]
    pub fn add_polygon_annotation(
        &self,
        index: usize,
        vertices: js_sys::Array,
        stroke: JsValue,
        fill: JsValue,
        width: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let value: JsValue = vertices.into();
        let mut edit = self.editable()?;
        edit.add_polygon_annotation(
            index,
            &points(&value, "vertices")?,
            optional_color(&stroke, "stroke")?,
            optional_color(&fill, "fill")?,
            width,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Polyline` annotation through `vertices` in `color` at `width`
    /// and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addPolylineAnnotation)]
    pub fn add_polyline_annotation(
        &self,
        index: usize,
        vertices: JsValue,
        color: JsValue,
        width: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_polyline_annotation(
            index,
            &points(&vertices, "vertices")?,
            color_arg(&color, "color")?,
            width,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set the catalog `/Version` name (or clear it with `null`) and return
    /// the updated PDF bytes.
    #[wasm_bindgen(js_name = setCatalogVersion)]
    pub fn set_catalog_version(
        &self,
        version: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_catalog_version(version.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog `/Version` entry and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearCatalogVersion)]
    pub fn clear_catalog_version(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_catalog_version().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Return the page's annotation path geometry as an array of objects
    /// `{subtype, rect, inkPaths, vertices}`.
    #[wasm_bindgen(js_name = annotationGeometry)]
    pub fn annotation_geometry(&self, index: usize) -> Result<JsValue, JsError> {
        let geometry = self.document.annotation_geometry(index).map_err(failure)?;
        let out = js_sys::Array::new();
        for item in geometry {
            let object = js_sys::Object::new();
            let _ = js_sys::Reflect::set(
                &object,
                &JsValue::from_str("subtype"),
                &JsValue::from_str(&item.subtype),
            );
            let rect = js_sys::Array::new();
            for value in [item.rect.x0, item.rect.y0, item.rect.x1, item.rect.y1] {
                rect.push(&JsValue::from_f64(value));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("rect"), &rect);
            let ink = js_sys::Array::new();
            for path in item.ink_paths {
                let path_array = js_sys::Array::new();
                for (x, y) in path {
                    let pair = js_sys::Array::new();
                    pair.push(&JsValue::from_f64(x));
                    pair.push(&JsValue::from_f64(y));
                    path_array.push(&pair);
                }
                ink.push(&path_array);
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("inkPaths"), &ink);
            let vertices = js_sys::Array::new();
            for (x, y) in item.vertices {
                let pair = js_sys::Array::new();
                pair.push(&JsValue::from_f64(x));
                pair.push(&JsValue::from_f64(y));
                vertices.push(&pair);
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("vertices"), &vertices);
            out.push(&object);
        }
        Ok(out.into())
    }
}
