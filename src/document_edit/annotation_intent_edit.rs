//! Annotation intent (`/IT`) authoring for Line, Polygon, PolyLine and
//! FreeText annotations (§12.5.6.7 Table 178, §12.5.6.9 Table 181,
//! §12.5.6.6 Table 174).

use super::authoring_text::name_object;
use crate::annotation_intent::valid_annotation_intent;
use crate::caps;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;
use alloc::string::String;

fn annotation_intent_subtype(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<String> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items
        .get(annotation_index)
        .cloned()
        .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
    let dict = match entry {
        Object::Reference(id) => edit.get_object(id)?.as_dict().cloned(),
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
    let Some(value) = dict.get(b"Subtype") else {
        return Err(Error::malformed("an annotation has no /Subtype"));
    };
    match edit.resolve(Some(value))? {
        Some(Object::Name(name)) => caps::bytes(&name),
        _ => Err(Error::malformed("an annotation /Subtype must be a name")),
    }
}

impl MutableDocument {
    /// Set or clear one annotation's `/IT` intent (§12.5.6.7 Table 178,
    /// §12.5.6.9 Table 181, §12.5.6.6 Table 174).
    ///
    /// `None` removes `/IT`. `Some(intent)` must be a non-empty name without
    /// control characters, within the crate's name cap, and valid for the
    /// annotation's subtype: `/Line` accepts `LineArrow` and `LineDimension`;
    /// `/Polygon` and `/PolyLine` accept `PolygonCloud`, `PolyLineDimension`
    /// and `PolygonDimension`; `/FreeText` accepts `FreeText`,
    /// `FreeTextCallout` and `FreeTextTypeWriter`; any other subtype accepts
    /// any valid name. Validation happens before the annotation changes and
    /// unrelated keys are preserved.
    pub fn set_page_annotation_intent(
        &mut self,
        index: usize,
        annotation_index: usize,
        intent: Option<&str>,
    ) -> Result<()> {
        let subtype = annotation_intent_subtype(self, index, annotation_index)?;
        let object = match intent {
            Some(value) => {
                let object = name_object(value, "an annotation /IT intent must not be empty")?;
                if value
                    .as_bytes()
                    .iter()
                    .any(|byte| *byte < 0x20 || *byte == 0x7f)
                {
                    return Err(Error::malformed(
                        "an annotation /IT intent must not contain control characters",
                    ));
                }
                if !valid_annotation_intent(&subtype, value) {
                    return Err(Error::malformed(
                        "an annotation /IT intent is not valid for its subtype",
                    ));
                }
                Some(object)
            }
            None => None,
        };
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("IT", value.clone());
            }
            None => {
                dict.remove(b"IT");
            }
        })
    }
}
