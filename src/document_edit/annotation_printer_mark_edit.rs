//! Printer's mark annotation `/MN` authoring (§12.5.6.20).

use crate::document::ObjectSource;
use crate::document_edit::printer_mark_annotation::validate_printer_mark_name;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

fn require_printer_mark(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<()> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items.get(annotation_index).cloned();
    let dict = match entry {
        Some(Object::Reference(id)) => edit.get_object(id)?.as_dict().cloned(),
        Some(Object::Dictionary(dict)) => Some(dict),
        _ => None,
    };
    let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
        Some(value) => ObjectSource::resolve(edit, Some(&value))?,
        None => None,
    };
    if subtype
        .and_then(|value| value.as_name().map(|name| name.to_vec()))
        .as_deref()
        != Some(&b"PrinterMark"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a PrinterMark annotation",
        ));
    }
    Ok(())
}

impl MutableDocument {
    /// Set or clear one `/PrinterMark` annotation's `/MN` printer's mark name
    /// (§12.5.6.20).
    ///
    /// The name must be non-empty, at most 64 bytes and free of control
    /// characters, matching [`Self::add_printer_mark_annotation`]; `None`
    /// removes `/MN`. Validation and the `/PrinterMark` subtype check happen
    /// before the annotation changes, and unrelated keys are preserved.
    pub fn set_page_annotation_printer_mark_name(
        &mut self,
        index: usize,
        annotation_index: usize,
        name: Option<&str>,
    ) -> Result<()> {
        if let Some(name) = name {
            validate_printer_mark_name(name)?;
        }
        require_printer_mark(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match name {
            Some(name) => {
                dict.insert("MN", Object::name(name));
            }
            None => {
                dict.remove(b"MN");
            }
        })
    }
}
