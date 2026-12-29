//! Wave 12 authoring bindings: field `/AA` actions, `/AcroForm /CO`
//! calculation order, widget `/MK` appearance characteristics and the
//! optional content default configuration.

use pdf2::{FieldAdditionalActionsDetail, FormFieldAppearances, WidgetAppearance};
use wasm_bindgen::prelude::*;

use super::action_detail_args::field_actions_detail_arg;
use super::failure;
use super::wave12_args::{
    calculation_order_arg, optional_content_default_arg, widget_appearance_arg,
};
use crate::PdfDocument;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn optional_text(object: &js_sys::Object, key: &str, value: Option<&str>) {
    set(object, key, value.map_or(JsValue::NULL, JsValue::from_str));
}

fn field_actions_value(aa: &FieldAdditionalActionsDetail) -> JsValue {
    let object = js_sys::Object::new();
    for (key, action) in [
        ("keystroke", aa.keystroke.as_ref()),
        ("format", aa.format.as_ref()),
        ("validate", aa.validate.as_ref()),
        ("calculate", aa.calculate.as_ref()),
    ] {
        set(
            &object,
            key,
            action.map_or(JsValue::NULL, crate::action_value::action_detail_object),
        );
    }
    object.into()
}

fn color_value(color: Option<[f64; 3]>) -> JsValue {
    match color {
        Some(color) => {
            let array = js_sys::Array::new();
            for component in color {
                array.push(&JsValue::from_f64(component));
            }
            array.into()
        }
        None => JsValue::NULL,
    }
}

fn appearance_value(appearance: &WidgetAppearance) -> JsValue {
    let object = js_sys::Object::new();
    set(&object, "background", color_value(appearance.background));
    set(&object, "border", color_value(appearance.border));
    set(
        &object,
        "rotation",
        JsValue::from_f64(appearance.rotation as f64),
    );
    optional_text(&object, "caption", appearance.caption.as_deref());
    object.into()
}

fn appearances_value(fields: &[FormFieldAppearances]) -> JsValue {
    let array = js_sys::Array::new();
    for field in fields {
        let object = js_sys::Object::new();
        set(&object, "name", JsValue::from_str(&field.name));
        let widgets = js_sys::Array::new();
        for widget in &field.widgets {
            widgets.push(&appearance_value(widget));
        }
        set(&object, "widgets", widgets.into());
        array.push(&object);
    }
    array.into()
}

#[wasm_bindgen]
impl PdfDocument {
    /// One field's `/AA` additional actions, or `null` when absent.
    #[wasm_bindgen(js_name = fieldAdditionalActions)]
    pub fn field_additional_actions(&self, field: &str) -> Result<JsValue, JsError> {
        let Some(aa) = self
            .document
            .field_additional_actions_detail(field)
            .map_err(failure)?
        else {
            return Ok(JsValue::NULL);
        };
        Ok(field_actions_value(&aa))
    }

    /// Replace one field's `/AA` triggers and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldAdditionalActions)]
    pub fn set_field_additional_actions(
        &self,
        field: &str,
        actions: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = field_actions_detail_arg(&actions)?;
        let mut edit = self.editable()?;
        edit.set_field_additional_actions_detail(field, &parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one field's `/AA` dictionary and return the updated bytes.
    #[wasm_bindgen(js_name = clearFieldAdditionalActions)]
    pub fn clear_field_additional_actions(
        &self,
        field: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_field_additional_actions_detail(field)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// The `/AcroForm /CO` calculation order as field names.
    #[wasm_bindgen(js_name = formCalculationOrder)]
    pub fn form_calculation_order(&self) -> Result<JsValue, JsError> {
        let order = self.document.form_calculation_order().map_err(failure)?;
        let array = js_sys::Array::new();
        for name in order {
            array.push(&JsValue::from_str(&name));
        }
        Ok(array.into())
    }

    /// Replace the `/AcroForm /CO` calculation order and return the bytes.
    #[wasm_bindgen(js_name = setFormCalculationOrder)]
    pub fn set_form_calculation_order(
        &self,
        fields: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let names = calculation_order_arg(&fields)?;
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut edit = self.editable()?;
        edit.set_form_calculation_order(&refs).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the `/AcroForm /CO` calculation order and return the bytes.
    #[wasm_bindgen(js_name = clearFormCalculationOrder)]
    pub fn clear_form_calculation_order(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_form_calculation_order().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Every form field's widget `/MK` appearance characteristics.
    #[wasm_bindgen(js_name = formFieldAppearances)]
    pub fn form_field_appearances(&self) -> Result<JsValue, JsError> {
        let fields = self.document.form_field_appearances().map_err(failure)?;
        Ok(appearances_value(&fields))
    }

    /// Set one widget's `/MK` appearance characteristics and return the bytes.
    #[wasm_bindgen(js_name = setFieldWidgetAppearance)]
    pub fn set_field_widget_appearance(
        &self,
        field: &str,
        widget_index: usize,
        appearance: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = widget_appearance_arg(&appearance)?;
        let mut edit = self.editable()?;
        edit.set_field_widget_appearance(field, widget_index, &parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one widget's `/MK` dictionary and return the updated bytes.
    #[wasm_bindgen(js_name = clearFieldWidgetAppearance)]
    pub fn clear_field_widget_appearance(
        &self,
        field: &str,
        widget_index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_field_widget_appearance(field, widget_index)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the optional content `/D` default configuration and return the
    /// updated bytes.
    ///
    /// Entries of `on` and `off` may be group names, object numbers or the
    /// `"<number> <generation>"` id strings `layers()` hands out; an omitted
    /// `baseState` keeps the document's current one. Optional layout fields
    /// `order` (nested id arrays), `rbgroups` (id arrays), `locked` (id array)
    /// and `listMode` (`AllPages` or `VisiblePages`) replace `/D`'s layout
    /// when any is given and are preserved otherwise.
    #[wasm_bindgen(js_name = setOptionalContentDefault)]
    pub fn set_optional_content_default(
        &self,
        configuration: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let content = self.document.optional_content().map_err(failure)?;
        let parsed = optional_content_default_arg(&configuration, content.as_ref())?;
        let mut edit = self.editable()?;
        edit.set_optional_content_default(&parsed.configuration)
            .map_err(failure)?;
        if parsed.has_layout {
            edit.set_optional_content_default_layout(&parsed.layout)
                .map_err(failure)?;
        }
        Self::saved(&edit)
    }
}
