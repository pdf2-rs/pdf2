//! Annotation `/ExData` external-data dictionary authoring (§12.5.2 Table 166).

use alloc::vec::Vec;

use crate::annotation_exdata::{AnnotationExData, AnnotationExDataValue, MAX_EXDATA_ENTRIES};
use crate::document_edit::authoring_text::{name_bytes, text_object};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

fn validate_key(key: &str) -> Result<Vec<u8>> {
    if key == "Type" || key == "Subtype" {
        return Err(Error::malformed(
            "an annotation /ExData entry key must not repeat /Type or /Subtype",
        ));
    }
    name_bytes(
        key,
        "an annotation /ExData entry key must not be empty or contain NUL",
    )
}

fn value_object(value: &AnnotationExDataValue) -> Result<Object> {
    match value {
        AnnotationExDataValue::Name(name) => Ok(Object::Name(name_bytes(
            name,
            "an annotation /ExData name must not be empty or contain NUL",
        )?)),
        AnnotationExDataValue::Text(text) => text_object(text),
        AnnotationExDataValue::Integer(value) => Ok(Object::Integer(*value)),
        AnnotationExDataValue::Real(value) => {
            if !value.is_finite() {
                return Err(Error::malformed(
                    "an annotation /ExData real must be finite",
                ));
            }
            Ok(Object::Real(*value))
        }
        AnnotationExDataValue::Boolean(value) => Ok(Object::Boolean(*value)),
    }
}

fn exdata_object(data: &AnnotationExData) -> Result<Dictionary> {
    let total = data.entries.len()
        + usize::from(data.type_name.is_some())
        + usize::from(data.subtype.is_some());
    if total > MAX_EXDATA_ENTRIES {
        return Err(Error::TooMany {
            what: "annotation /ExData entries",
            limit: MAX_EXDATA_ENTRIES,
        });
    }
    let mut dict = Dictionary::new();
    if let Some(name) = &data.type_name {
        dict.insert(
            "Type",
            Object::Name(name_bytes(
                name,
                "an annotation /ExData /Type must not be empty or contain NUL",
            )?),
        );
    }
    if let Some(name) = &data.subtype {
        dict.insert(
            "Subtype",
            Object::Name(name_bytes(
                name,
                "an annotation /ExData /Subtype must not be empty or contain NUL",
            )?),
        );
    }
    let mut seen: Vec<Vec<u8>> = Vec::with_capacity(data.entries.len());
    for (key, value) in &data.entries {
        let key = validate_key(key)?;
        if seen.contains(&key) {
            return Err(Error::malformed(
                "an annotation /ExData entry key must be unique",
            ));
        }
        let value = value_object(value)?;
        seen.push(key.clone());
        dict.insert(key, value);
    }
    Ok(dict)
}

impl MutableDocument {
    /// Set or clear one annotation's `/ExData` external-data dictionary
    /// (§12.5.2 Table 166).
    ///
    /// `Some` writes a dictionary with `/Type` and `/Subtype` names and the
    /// scalar entries in order; `None` removes `/ExData`. The whole model is
    /// validated before the annotation changes: at most
    /// [`MAX_EXDATA_ENTRIES`] entries including `/Type` and `/Subtype`, bounded
    /// non-empty names without NUL, bounded text strings, finite reals, unique
    /// entry keys other than `/Type` and `/Subtype`. The annotation's unrelated
    /// keys are preserved.
    pub fn set_page_annotation_exdata(
        &mut self,
        index: usize,
        annotation_index: usize,
        data: Option<&AnnotationExData>,
    ) -> Result<()> {
        let object = match data {
            Some(data) => Some(Object::Dictionary(exdata_object(data)?)),
            None => None,
        };
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("ExData", value.clone());
            }
            None => {
                dict.remove(b"ExData");
            }
        })
    }
}
