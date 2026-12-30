//! Wave 16 annotation property bindings: review state, highlight mode, line
//! endings, popup links, optional-content assignment and additional actions.

use pdf2::{
    ActionDetail, AnnotationAdditionalActions, AnnotationBorderEffect, AnnotationReviewState,
    LineEndings, ObjectId,
};
use wasm_bindgen::prelude::*;

use super::failure;
use crate::PdfDocument;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn id_string(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn optional_id(id: Option<ObjectId>) -> JsValue {
    id.map_or(JsValue::NULL, |id| JsValue::from_str(&id_string(id)))
}

fn optional_index(index: Option<usize>) -> JsValue {
    index.map_or(JsValue::NULL, |index| JsValue::from_f64(index as f64))
}

fn action_trigger(value: &JsValue, key: &str, path: &str) -> Result<Option<ActionDetail>, JsError> {
    let entry = super::wave11_args::field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    super::action_detail_args::action_detail_arg(&entry, &format!("{path}.{key}")).map(Some)
}

fn annotation_actions_arg(
    value: &JsValue,
    path: &str,
) -> Result<AnnotationAdditionalActions, JsError> {
    super::wave11_args::require_object(value, path)?;
    super::wave11_args::check_keys(
        value,
        &["enter", "exit", "mouseDown", "mouseUp", "focus", "blur"],
        path,
    )?;
    Ok(AnnotationAdditionalActions {
        enter: action_trigger(value, "enter", path)?,
        exit: action_trigger(value, "exit", path)?,
        mouse_down: action_trigger(value, "mouseDown", path)?,
        mouse_up: action_trigger(value, "mouseUp", path)?,
        focus: action_trigger(value, "focus", path)?,
        blur: action_trigger(value, "blur", path)?,
    })
}

fn set_action(object: &js_sys::Object, key: &str, action: Option<&ActionDetail>) {
    set(
        object,
        key,
        action.map_or(JsValue::NULL, crate::action_value::action_detail_object),
    );
}

fn layer_id(text: &str, content: &pdf2::OptionalContent) -> Result<ObjectId, JsError> {
    if let Some(group) = content
        .groups
        .iter()
        .find(|group| group.name.as_deref() == Some(text))
    {
        return Ok(group.id);
    }
    let mut parts = text.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or_else(|| {
            JsError::new(&format!(
                "`{text}` is not an optional content layer name or id"
            ))
        })?;
    let generation = match parts.next() {
        Some(part) => part
            .parse::<u16>()
            .map_err(|_| JsError::new(&format!("`{text}` is not a layer name or id")))?,
        None => 0,
    };
    if parts.next().is_some() {
        return Err(JsError::new(&format!("`{text}` is not a layer name or id")));
    }
    Ok(ObjectId::new(number, generation))
}

#[wasm_bindgen]
impl PdfDocument {
    /// Annotation review states (`/StateModel` and `/State`) in `/Annots`
    /// order; entries without a state are `null`.
    #[wasm_bindgen(js_name = pageAnnotationReviewStates)]
    pub fn page_annotation_review_states(&self, index: usize) -> Result<JsValue, JsError> {
        let states = self
            .document
            .page_annotation_review_states(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for state in states {
            let Some(state) = state else {
                array.push(&JsValue::NULL);
                continue;
            };
            let object = js_sys::Object::new();
            set(&object, "model", JsValue::from_str(&state.model));
            set(&object, "state", JsValue::from_str(&state.state));
            array.push(&object.into());
        }
        Ok(array.into())
    }

    /// Annotation `/H` highlighting modes in `/Annots` order; absent entries
    /// are `null`.
    #[wasm_bindgen(js_name = pageAnnotationHighlightModes)]
    pub fn page_annotation_highlight_modes(&self, index: usize) -> Result<JsValue, JsError> {
        let modes = self
            .document
            .page_annotation_highlight_modes(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for mode in modes {
            array.push(&mode.as_deref().map_or(JsValue::NULL, JsValue::from_str));
        }
        Ok(array.into())
    }

    /// Annotation `/LE` line endings in `/Annots` order as `[start, end]`
    /// arrays, or `null` when absent.
    #[wasm_bindgen(js_name = pageAnnotationLineEndings)]
    pub fn page_annotation_line_endings(&self, index: usize) -> Result<JsValue, JsError> {
        let endings = self
            .document
            .page_annotation_line_endings(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for ending in endings {
            let Some(ending) = ending else {
                array.push(&JsValue::NULL);
                continue;
            };
            let pair = js_sys::Array::new();
            pair.push(&JsValue::from_str(&ending.start));
            pair.push(&JsValue::from_str(&ending.end));
            array.push(&pair.into());
        }
        Ok(array.into())
    }

    /// Annotation `/Popup` and `/Parent` links in `/Annots` order; entries
    /// with neither link are `null`.
    #[wasm_bindgen(js_name = pageAnnotationPopups)]
    pub fn page_annotation_popups(&self, index: usize) -> Result<JsValue, JsError> {
        let popups = self
            .document
            .page_annotation_popups(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for popup in popups {
            let Some(popup) = popup else {
                array.push(&JsValue::NULL);
                continue;
            };
            let object = js_sys::Object::new();
            set(&object, "popup", optional_id(popup.popup));
            set(&object, "popupIndex", optional_index(popup.popup_index));
            set(&object, "parent", optional_id(popup.parent));
            set(&object, "parentIndex", optional_index(popup.parent_index));
            array.push(&object.into());
        }
        Ok(array.into())
    }

    /// Annotation `/OC` references in `/Annots` order as `"number generation"`
    /// id strings, or `null` when absent.
    #[wasm_bindgen(js_name = pageAnnotationOptionalContent)]
    pub fn page_annotation_optional_content(&self, index: usize) -> Result<JsValue, JsError> {
        let ids = self
            .document
            .page_annotation_optional_content(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for id in ids {
            array.push(&optional_id(id));
        }
        Ok(array.into())
    }

    /// Set or clear one annotation's review `model`/`state`; both `null`
    /// clears the pair. Returns the incrementally updated bytes.
    #[wasm_bindgen(js_name = setAnnotationReviewState)]
    pub fn set_annotation_review_state(
        &self,
        index: usize,
        annotation_index: usize,
        model: Option<String>,
        state: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let pair = match (model, state) {
            (None, None) => None,
            (Some(model), Some(state)) => Some(AnnotationReviewState { model, state }),
            _ => {
                return Err(JsError::new(
                    "annotation review state needs both `model` and `state`, or neither",
                ));
            }
        };
        let mut edit = self.editable()?;
        edit.set_page_annotation_review_state(index, annotation_index, pair.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/H` highlighting mode. Returns the bytes.
    #[wasm_bindgen(js_name = setAnnotationHighlightMode)]
    pub fn set_annotation_highlight_mode(
        &self,
        index: usize,
        annotation_index: usize,
        mode: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_highlight_mode(index, annotation_index, mode.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/LE` line endings; both `null` clears.
    #[wasm_bindgen(js_name = setAnnotationLineEndings)]
    pub fn set_annotation_line_endings(
        &self,
        index: usize,
        annotation_index: usize,
        start: Option<String>,
        end: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let endings = match (start, end) {
            (None, None) => None,
            (Some(start), Some(end)) => Some(LineEndings { start, end }),
            _ => {
                return Err(JsError::new(
                    "annotation line endings need both `start` and `end`, or neither",
                ));
            }
        };
        let mut edit = self.editable()?;
        edit.set_page_annotation_line_endings(index, annotation_index, endings.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Link one annotation to a popup annotation, or pass `null` to clear the
    /// links. Returns the incrementally updated bytes.
    #[wasm_bindgen(js_name = setAnnotationPopup)]
    pub fn set_annotation_popup(
        &self,
        index: usize,
        annotation_index: usize,
        popup: Option<usize>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        match popup {
            Some(popup_index) => {
                edit.set_page_annotation_popup(index, annotation_index, popup_index)
            }
            None => edit.clear_page_annotation_popup(index, annotation_index),
        }
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Assign one annotation to an optional-content layer by name or id, or
    /// pass `null` to clear `/OC`.
    #[wasm_bindgen(js_name = setAnnotationOptionalContent)]
    pub fn set_annotation_optional_content(
        &self,
        index: usize,
        annotation_index: usize,
        layer: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let group = match layer.as_deref() {
            None => None,
            Some(text) => {
                let content = self
                    .document
                    .optional_content()
                    .map_err(failure)?
                    .ok_or_else(|| {
                        JsError::new("the catalog declares no optional content groups")
                    })?;
                Some(layer_id(text, &content)?)
            }
        };
        let mut edit = self.editable()?;
        edit.set_page_annotation_optional_content(index, annotation_index, group)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Annotation `/AS` appearance state names in `/Annots` order; absent
    /// entries are `null`.
    #[wasm_bindgen(js_name = pageAnnotationAppearanceStates)]
    pub fn page_annotation_appearance_states(&self, index: usize) -> Result<JsValue, JsError> {
        let states = self
            .document
            .page_annotation_appearance_states(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for state in states {
            array.push(&state.as_deref().map_or(JsValue::NULL, JsValue::from_str));
        }
        Ok(array.into())
    }

    /// Annotation `/RC` rich-text strings in `/Annots` order; absent entries
    /// are `null`.
    #[wasm_bindgen(js_name = pageAnnotationRichText)]
    pub fn page_annotation_rich_text(&self, index: usize) -> Result<JsValue, JsError> {
        let entries = self
            .document
            .page_annotation_rich_text(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for entry in entries {
            array.push(
                &entry
                    .as_ref()
                    .map_or(JsValue::NULL, |rich| JsValue::from_str(&rich.text)),
            );
        }
        Ok(array.into())
    }

    /// Set or clear one annotation's `/RC` rich-text string. Returns the
    /// incrementally updated PDF bytes.
    #[wasm_bindgen(js_name = setAnnotationRichText)]
    pub fn set_annotation_rich_text(
        &self,
        index: usize,
        annotation_index: usize,
        rich_text: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_rich_text(index, annotation_index, rich_text.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/AS` appearance state. Returns the
    /// incrementally updated PDF bytes.
    #[wasm_bindgen(js_name = setAnnotationAppearanceState)]
    pub fn set_annotation_appearance_state(
        &self,
        index: usize,
        annotation_index: usize,
        state: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_appearance_state(index, annotation_index, state.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Annotation `/AA` additional actions in `/Annots` order; entries
    /// without `/AA` are `null`, and each action is an action object.
    #[wasm_bindgen(js_name = pageAnnotationAdditionalActions)]
    pub fn page_annotation_additional_actions(&self, index: usize) -> Result<JsValue, JsError> {
        let entries = self
            .document
            .page_annotation_additional_actions(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for entry in entries {
            let Some(actions) = entry else {
                array.push(&JsValue::NULL);
                continue;
            };
            let object = js_sys::Object::new();
            set_action(&object, "enter", actions.enter.as_ref());
            set_action(&object, "exit", actions.exit.as_ref());
            set_action(&object, "mouseDown", actions.mouse_down.as_ref());
            set_action(&object, "mouseUp", actions.mouse_up.as_ref());
            set_action(&object, "focus", actions.focus.as_ref());
            set_action(&object, "blur", actions.blur.as_ref());
            array.push(&object.into());
        }
        Ok(array.into())
    }

    /// Annotation `/BE` border effects in `/Annots` order; absent entries are
    /// `null`, others are `{ style, intensity }` objects.
    #[wasm_bindgen(js_name = pageAnnotationBorderEffects)]
    pub fn page_annotation_border_effects(&self, index: usize) -> Result<JsValue, JsError> {
        let effects = self
            .document
            .page_annotation_border_effects(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for effect in effects {
            let Some(effect) = effect else {
                array.push(&JsValue::NULL);
                continue;
            };
            let object = js_sys::Object::new();
            set(&object, "style", JsValue::from_str(&effect.style));
            set(&object, "intensity", JsValue::from_f64(effect.intensity));
            array.push(&object.into());
        }
        Ok(array.into())
    }

    /// Set one annotation's `/BE` border effect (`style` `S` or `C`,
    /// `intensity` in `0..=2`), or pass both `null` to clear `/BE`. Returns
    /// the incrementally updated bytes.
    #[wasm_bindgen(js_name = setAnnotationBorderEffect)]
    pub fn set_annotation_border_effect(
        &self,
        index: usize,
        annotation_index: usize,
        style: Option<String>,
        intensity: Option<f64>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        match (style, intensity) {
            (None, None) => edit.clear_page_annotation_border_effect(index, annotation_index),
            (style, intensity) => edit.set_page_annotation_border_effect(
                index,
                annotation_index,
                &AnnotationBorderEffect {
                    style: style.unwrap_or_else(|| "S".into()),
                    intensity: intensity.unwrap_or(0.0),
                },
            ),
        }
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace one annotation's `/AA` triggers, or pass `null` to clear
    /// `/AA`; `/Fo` and `/Bl` require a `/Subtype /Widget` target. Returns the
    /// incrementally updated bytes.
    #[wasm_bindgen(js_name = setAnnotationAdditionalActions)]
    pub fn set_annotation_additional_actions(
        &self,
        index: usize,
        annotation_index: usize,
        actions: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        if actions.is_null() || actions.is_undefined() {
            edit.clear_page_annotation_additional_actions(index, annotation_index)
                .map_err(failure)?;
        } else {
            let parsed = annotation_actions_arg(&actions, "additionalActions")?;
            edit.set_page_annotation_additional_actions(index, annotation_index, &parsed)
                .map_err(failure)?;
        }
        Self::saved(&edit)
    }
}
