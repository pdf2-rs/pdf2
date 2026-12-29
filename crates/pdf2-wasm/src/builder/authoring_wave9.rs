//! Builder bindings for transition effects and page transparency groups.

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::failure;

fn page_group_arg(value: &JsValue) -> Result<pdf2::PageGroup, JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new("page group must be an object"));
    }
    let object: js_sys::Object = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("page group must be an object"))?;
    for key in js_sys::Object::keys(&object).iter() {
        let name = key.as_string().unwrap_or_default();
        if !matches!(name.as_str(), "colorSpace" | "isolated" | "knockout") {
            return Err(JsError::new(&format!("page group: unknown field `{name}`")));
        }
    }
    let field = |key: &str| -> Result<JsValue, JsError> {
        js_sys::Reflect::get(value, &JsValue::from_str(key))
            .map_err(|_| JsError::new(&format!("reading `{key}`")))
    };
    let color = field("colorSpace")?;
    let color_space = if color.is_undefined() || color.is_null() {
        None
    } else {
        Some(
            color
                .as_string()
                .ok_or_else(|| JsError::new("page group `colorSpace` must be a string or null"))?,
        )
    };
    let flag = |key: &str| -> Result<bool, JsError> {
        let value = field(key)?;
        if value.is_undefined() || value.is_null() {
            Ok(false)
        } else {
            value
                .as_bool()
                .ok_or_else(|| JsError::new(&format!("page group `{key}` must be boolean")))
        }
    };
    Ok(pdf2::PageGroup {
        color_space,
        isolated: flag("isolated")?,
        knockout: flag("knockout")?,
    })
}

#[wasm_bindgen]
impl PdfBuilder {
    /// Set or clear `/Dm`, `/M` and `/Di` on a page `/Trans`.
    #[wasm_bindgen(js_name = setPageTransitionEffect)]
    pub fn set_page_transition_effect(
        &mut self,
        index: usize,
        dimension: Option<String>,
        motion: Option<String>,
        direction: Option<f64>,
    ) -> Result<(), JsError> {
        let direction = match direction {
            None => None,
            Some(value)
                if value.is_finite()
                    && value.fract() == 0.0
                    && value >= i64::MIN as f64
                    && value <= i64::MAX as f64 =>
            {
                Some(value as i64)
            }
            Some(_) => return Err(JsError::new("transition direction must be an integer")),
        };
        self.builder
            .set_page_transition_effect(index, dimension.as_deref(), motion.as_deref(), direction)
            .map_err(failure)
    }

    /// Set page `index`'s `/Group` transparency group attributes.
    #[wasm_bindgen(js_name = setPageGroup)]
    pub fn set_page_group(&mut self, index: usize, group: JsValue) -> Result<(), JsError> {
        let parsed = page_group_arg(&group)?;
        self.builder.set_page_group(index, &parsed).map_err(failure)
    }

    /// Remove page `index`'s `/Group`, if present.
    #[wasm_bindgen(js_name = clearPageGroup)]
    pub fn clear_page_group(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_group(index).map_err(failure)
    }

    /// Set page `index`'s `/BoxColorInfo` styles.
    #[wasm_bindgen(js_name = setPageBoxColorInfo)]
    pub fn set_page_box_color_info(&mut self, index: usize, info: JsValue) -> Result<(), JsError> {
        let parsed = crate::page_prepress::box_color_info_arg(&info)?;
        self.builder
            .set_page_box_color_info(index, &parsed)
            .map_err(failure)
    }

    /// Remove page `index`'s `/BoxColorInfo`, if present.
    #[wasm_bindgen(js_name = clearPageBoxColorInfo)]
    pub fn clear_page_box_color_info(&mut self, index: usize) -> Result<(), JsError> {
        self.builder
            .clear_page_box_color_info(index)
            .map_err(failure)
    }

    /// Set page `index`'s `/SeparationInfo`.
    #[wasm_bindgen(js_name = setPageSeparationInfo)]
    pub fn set_page_separation_info(&mut self, index: usize, info: JsValue) -> Result<(), JsError> {
        let parsed = crate::page_prepress::separation_info_arg(&info)?;
        self.builder
            .set_page_separation_info(index, &parsed)
            .map_err(failure)
    }

    /// Remove page `index`'s `/SeparationInfo`, if present.
    #[wasm_bindgen(js_name = clearPageSeparationInfo)]
    pub fn clear_page_separation_info(&mut self, index: usize) -> Result<(), JsError> {
        self.builder
            .clear_page_separation_info(index)
            .map_err(failure)
    }
}
