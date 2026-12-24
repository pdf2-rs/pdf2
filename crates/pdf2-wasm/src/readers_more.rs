//! Additional read-only convenience bindings.

use wasm_bindgen::prelude::*;

use crate::{PdfDocument, set_optional};

fn failure(error: pdf2::Error) -> JsError {
    JsError::new(&error.to_string())
}

#[wasm_bindgen]
impl PdfDocument {
    /// `/OutputCondition` strings in declaration order, empty when absent.
    #[wasm_bindgen(js_name = outputIntentConditions)]
    pub fn output_intent_conditions(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .output_intent_conditions()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// `/RegistryName` strings in declaration order, empty when absent.
    #[wasm_bindgen(js_name = outputIntentRegistryNames)]
    pub fn output_intent_registry_names(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .output_intent_registry_names()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// `/Info` strings in declaration order, empty when absent.
    #[wasm_bindgen(js_name = outputIntentInfos)]
    pub fn output_intent_infos(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .output_intent_infos()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// `/Type` names for each requirement, empty when absent.
    #[wasm_bindgen(js_name = requirementTypes)]
    pub fn requirement_types(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .requirement_types()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// `/Info` descriptions for each requirement, empty when absent.
    #[wasm_bindgen(js_name = requirementInfos)]
    pub fn requirement_infos(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .requirement_infos()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// Names of AcroForm fields whose Required flag is set.
    #[wasm_bindgen(js_name = formFieldRequiredNames)]
    pub fn form_field_required_names(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_required_names().map_err(failure)
    }

    /// Names of AcroForm fields whose Multiline flag is set.
    #[wasm_bindgen(js_name = formFieldMultilineNames)]
    pub fn form_field_multiline_names(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_multiline_names().map_err(failure)
    }

    /// Names of AcroForm fields whose Password flag is set.
    #[wasm_bindgen(js_name = formFieldPasswordNames)]
    pub fn form_field_password_names(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_password_names().map_err(failure)
    }

    /// Number of embedded files in the document.
    #[wasm_bindgen(js_name = embeddedFileCount)]
    pub fn embedded_file_count(&self) -> Result<usize, JsError> {
        self.document.embedded_file_count().map_err(failure)
    }

    /// Number of associated files declared on the catalog and pages.
    #[wasm_bindgen(js_name = associatedFileCount)]
    pub fn associated_file_count(&self) -> Result<usize, JsError> {
        self.document.associated_file_count().map_err(failure)
    }

    /// AcroForm field values as text, empty when absent.
    #[wasm_bindgen(js_name = formFieldValues)]
    pub fn form_field_values(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_values().map_err(failure)
    }

    /// AcroForm field default values as text, empty when absent.
    #[wasm_bindgen(js_name = formFieldDefaultValues)]
    pub fn form_field_default_values(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_default_values().map_err(failure)
    }

    /// Names of choice AcroForm fields in document order.
    #[wasm_bindgen(js_name = formFieldChoiceNames)]
    pub fn form_field_choice_names(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_choice_names().map_err(failure)
    }

    /// Names of signature AcroForm fields in document order.
    #[wasm_bindgen(js_name = formFieldSignatureNames)]
    pub fn form_field_signature_names(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_signature_names().map_err(failure)
    }

    /// Page /Trans /S transition style, or null when absent.
    #[wasm_bindgen(js_name = pageTransitionStyle)]
    pub fn page_transition_style(&self, index: usize) -> Result<Option<String>, JsError> {
        self.document.page_transition_style(index).map_err(failure)
    }

    /// Page /Trans /D transition duration in seconds, or null when absent.
    #[wasm_bindgen(js_name = pageTransitionDuration)]
    pub fn page_transition_duration(&self, index: usize) -> Result<Option<f64>, JsError> {
        self.document
            .page_transition_duration(index)
            .map_err(failure)
    }

    /// Page /Trans /Dm transition dimension, or null when absent.
    #[wasm_bindgen(js_name = pageTransitionDimension)]
    pub fn page_transition_dimension(&self, index: usize) -> Result<Option<String>, JsError> {
        self.document
            .page_transition_dimension(index)
            .map_err(failure)
    }

    /// Page /Trans /M transition motion, or null when absent.
    #[wasm_bindgen(js_name = pageTransitionMotion)]
    pub fn page_transition_motion(&self, index: usize) -> Result<Option<String>, JsError> {
        self.document.page_transition_motion(index).map_err(failure)
    }

    /// Page /Trans /Di transition direction, or null when absent.
    #[wasm_bindgen(js_name = pageTransitionDirection)]
    pub fn page_transition_direction(&self, index: usize) -> Result<Option<String>, JsError> {
        self.document
            .page_transition_direction(index)
            .map_err(failure)
    }

    /// Indirect /DestOutputProfile object ids, empty when absent.
    #[wasm_bindgen(js_name = outputIntentDestinationProfiles)]
    pub fn output_intent_destination_profiles(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .output_intent_destination_profiles()
            .map_err(failure)?
            .into_iter()
            .map(|id| id.map_or_else(String::new, |id| format!("{} {}", id.number, id.generation)))
            .collect())
    }
}

#[wasm_bindgen]
impl PdfDocument {
    /// The structured XMP metadata fields as an object, or `null` when absent.
    #[wasm_bindgen(js_name = metadataFields)]
    pub fn metadata_fields(&self) -> Result<JsValue, JsError> {
        let fields = self
            .document
            .metadata_fields()
            .map_err(|error| JsError::new(&error.to_string()))?;
        let Some(fields) = fields else {
            return Ok(JsValue::NULL);
        };
        let extras = self
            .document
            .metadata_extras()
            .map_err(|error| JsError::new(&error.to_string()))?
            .unwrap_or_default();
        let object = js_sys::Object::new();
        for (key, value) in [
            ("title", fields.title.as_deref()),
            ("creator", fields.creator.as_deref()),
            ("description", fields.description.as_deref()),
            ("producer", fields.producer.as_deref()),
            ("creationDate", fields.creation_date.as_deref()),
            ("modificationDate", fields.modification_date.as_deref()),
            ("language", extras.language.as_deref()),
        ] {
            set_optional(&object, key, value);
        }
        let keywords = js_sys::Array::new();
        for keyword in &extras.keywords {
            keywords.push(&JsValue::from_str(keyword));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("keywords"), &keywords.into());
        Ok(object.into())
    }
}
