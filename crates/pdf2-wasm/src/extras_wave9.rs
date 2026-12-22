//! Form metadata, transition effects, page groups, additional actions and
//! collections on the wasm boundary.

use pdf2::{CatalogAdditionalActions, PageAdditionalActions, PageGroup};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::editing::failure;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    set(object, key, value.map_or(JsValue::NULL, JsValue::from_str));
}

fn action_value(action: Option<&pdf2::Action>) -> JsValue {
    action.map_or(JsValue::NULL, crate::action_value::action_object)
}

fn page_group_arg(value: &JsValue) -> Result<PageGroup, JsError> {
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
    Ok(PageGroup {
        color_space,
        isolated: flag("isolated")?,
        knockout: flag("knockout")?,
    })
}

fn angle_arg(value: Option<f64>) -> Result<Option<i64>, JsError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if !value.is_finite()
        || value.fract() != 0.0
        || value < i64::MIN as f64
        || value > i64::MAX as f64
    {
        return Err(JsError::new("transition direction must be an integer"));
    }
    Ok(Some(value as i64))
}

impl PdfDocument {
    fn set_field_text(
        &self,
        field: &str,
        key: u8,
        value: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        match key {
            b'T' => edit.set_field_tooltip(field, value.as_deref()),
            b'M' => edit.set_field_mapping_name(field, value.as_deref()),
            b'R' => edit.set_field_rich_text(field, value.as_deref()),
            _ => edit.set_field_default_style(field, value.as_deref()),
        }
        .map_err(failure)?;
        Self::saved(&edit)
    }
}

#[wasm_bindgen]
impl PdfDocument {
    /// Set or clear a field's `/TU` tooltip.
    #[wasm_bindgen(js_name = setFieldTooltip)]
    pub fn set_field_tooltip(
        &self,
        field: &str,
        value: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        self.set_field_text(field, b'T', value)
    }
    /// Set or clear a field's `/TM` mapping name.
    #[wasm_bindgen(js_name = setFieldMappingName)]
    pub fn set_field_mapping_name(
        &self,
        field: &str,
        value: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        self.set_field_text(field, b'M', value)
    }
    /// Set or clear a field's `/RV` rich-text value.
    #[wasm_bindgen(js_name = setFieldRichText)]
    pub fn set_field_rich_text(
        &self,
        field: &str,
        value: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        self.set_field_text(field, b'R', value)
    }
    /// Set or clear a field's `/DS` default style.
    #[wasm_bindgen(js_name = setFieldDefaultStyle)]
    pub fn set_field_default_style(
        &self,
        field: &str,
        value: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        self.set_field_text(field, b'D', value)
    }

    /// Set or clear `/Dm`, `/M` and `/Di` on a page `/Trans`.
    #[wasm_bindgen(js_name = setPageTransitionEffect)]
    pub fn set_page_transition_effect(
        &self,
        index: usize,
        dimension: Option<String>,
        motion: Option<String>,
        direction: Option<f64>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let direction = angle_arg(direction)?;
        let mut edit = self.editable()?;
        edit.set_page_transition_effect(index, dimension.as_deref(), motion.as_deref(), direction)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// A page's `/Group` transparency attributes, or null when absent.
    #[wasm_bindgen(js_name = pageGroup)]
    pub fn page_group(&self, index: usize) -> Result<JsValue, JsError> {
        let Some(group) = self
            .document
            .page_group(index)
            .map_err(|error| JsError::new(&error.to_string()))?
        else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        optional(&object, "colorSpace", group.color_space.as_deref());
        set(&object, "isolated", JsValue::from_bool(group.isolated));
        set(&object, "knockout", JsValue::from_bool(group.knockout));
        Ok(object.into())
    }

    /// Set page `index`'s `/Group` and return the updated bytes.
    #[wasm_bindgen(js_name = setPageGroup)]
    pub fn set_page_group(
        &self,
        index: usize,
        group: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = page_group_arg(&group)?;
        let mut edit = self.editable()?;
        edit.set_page_group(index, &parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page `index`'s `/Group` and return the updated bytes.
    #[wasm_bindgen(js_name = clearPageGroup)]
    pub fn clear_page_group(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_group(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// The catalog `/AA` triggers as an object, or null when absent.
    #[wasm_bindgen(js_name = catalogAdditionalActions)]
    pub fn catalog_additional_actions(&self) -> Result<JsValue, JsError> {
        let Some(aa) = self
            .document
            .catalog_additional_actions()
            .map_err(|error| JsError::new(&error.to_string()))?
        else {
            return Ok(JsValue::NULL);
        };
        Ok(catalog_actions_value(&aa))
    }

    /// A page's `/AA` triggers as an object, or null when absent.
    #[wasm_bindgen(js_name = pageAdditionalActions)]
    pub fn page_additional_actions(&self, index: usize) -> Result<JsValue, JsError> {
        let Some(aa) = self
            .document
            .page_additional_actions(index)
            .map_err(|error| JsError::new(&error.to_string()))?
        else {
            return Ok(JsValue::NULL);
        };
        Ok(page_actions_value(&aa))
    }

    /// The catalog `/Collection` dictionary, or null when absent.
    #[wasm_bindgen(js_name = collection)]
    pub fn collection(&self) -> Result<JsValue, JsError> {
        let Some(collection) = self
            .document
            .collection()
            .map_err(|error| JsError::new(&error.to_string()))?
        else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        optional(&object, "view", collection.view.as_deref());
        match &collection.sort {
            Some(sort) => {
                let sort_object = js_sys::Object::new();
                set(&sort_object, "key", JsValue::from_str(&sort.key));
                set(
                    &sort_object,
                    "ascending",
                    JsValue::from_bool(sort.ascending),
                );
                set(&object, "sort", sort_object.into());
            }
            None => set(&object, "sort", JsValue::NULL),
        }
        let fields = js_sys::Array::new();
        for field in &collection.fields {
            let item = js_sys::Object::new();
            set(&item, "name", JsValue::from_str(&field.name));
            set(&item, "subtype", JsValue::from_str(&field.subtype));
            set(
                &item,
                "order",
                field
                    .order
                    .map_or(JsValue::NULL, |order| JsValue::from_f64(order as f64)),
            );
            set(&item, "readOnly", JsValue::from_bool(field.read_only));
            set(&item, "hidden", JsValue::from_bool(field.hidden));
            set(&item, "editable", JsValue::from_bool(field.editable));
            fields.push(&item);
        }
        set(&object, "fields", fields.into());
        Ok(object.into())
    }
}

fn catalog_actions_value(aa: &CatalogAdditionalActions) -> JsValue {
    let object = js_sys::Object::new();
    set(&object, "willClose", action_value(aa.will_close.as_ref()));
    set(&object, "willSave", action_value(aa.will_save.as_ref()));
    set(&object, "didSave", action_value(aa.did_save.as_ref()));
    set(&object, "willPrint", action_value(aa.will_print.as_ref()));
    set(&object, "didPrint", action_value(aa.did_print.as_ref()));
    object.into()
}

fn page_actions_value(aa: &PageAdditionalActions) -> JsValue {
    let object = js_sys::Object::new();
    set(&object, "open", action_value(aa.open.as_ref()));
    set(&object, "close", action_value(aa.close.as_ref()));
    object.into()
}
