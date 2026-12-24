//! Authoring signature form fields (§12.7.2, §12.7.4.5).

use super::form_create::{
    append_field_to_acro_form, check_new_field_name, editable_page, ensure_acro_form, pdf_string,
    push_page_annotation, rect_object, validate_field_name, validate_field_rect,
};
use crate::edit::MutableDocument;
use crate::error::Result;
use crate::form_create::SignatureFieldSpec;
use crate::object::{Dictionary, Object, ObjectId};

impl MutableDocument {
    /// Add a signature field widget to `page_index` (§12.7.4.5).
    ///
    /// The field is a single indirect dictionary carrying both the field
    /// entries (`/FT /Sig`, `/T`, `/Ff`, `/TU`) and the widget entries
    /// (`/Subtype /Widget`, `/Rect`, `/P`, `/F 4`). It is appended to the
    /// catalog's `/AcroForm /Fields` and the page's `/Annots`, and
    /// `/AcroForm /SigFlags` bit 1 is set to record that signatures exist. A
    /// missing `/AcroForm` is created. Refusals leave the overlay unchanged.
    pub fn add_signature_field(
        &mut self,
        page_index: usize,
        rect: crate::Rect,
        spec: &SignatureFieldSpec,
    ) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_signature_field_inner(page_index, rect, spec))
    }

    fn add_signature_field_inner(
        &mut self,
        page_index: usize,
        rect: crate::Rect,
        spec: &SignatureFieldSpec,
    ) -> Result<ObjectId> {
        let name = validate_field_name(&spec.name)?;
        let rect = validate_field_rect(rect)?;
        if let Some(tooltip) = &spec.tooltip {
            crate::caps::check_text(tooltip)?;
        }
        let (page_id, _page) = editable_page(self, page_index)?;
        let (acro_id, mut acro) = ensure_acro_form(self)?;
        check_new_field_name(self, &acro, &name)?;
        let mut flags = 0_i64;
        if spec.read_only {
            flags |= 1;
        }
        if spec.required {
            flags |= 2;
        }
        let mut dict = Dictionary::new();
        dict.insert("Type", Object::name("Annot"));
        dict.insert("Subtype", Object::name("Widget"));
        dict.insert("FT", Object::name("Sig"));
        dict.insert("T", pdf_string(&name)?);
        dict.insert("Rect", rect_object(rect));
        dict.insert("P", Object::Reference(page_id));
        dict.insert("F", Object::Integer(4));
        if flags != 0 {
            dict.insert("Ff", Object::Integer(flags));
        }
        if let Some(tooltip) = &spec.tooltip {
            dict.insert("TU", pdf_string(tooltip)?);
        }
        let field_id = self.try_add_object(Object::Dictionary(dict))?;
        push_page_annotation(self, page_id, field_id)?;
        append_field_to_acro_form(self, acro_id, &mut acro, field_id)?;
        let sig_flags = acro
            .get(b"SigFlags")
            .and_then(Object::as_integer)
            .unwrap_or(0)
            | 1;
        if !matches!(acro.get(b"SigFlags"), Some(Object::Integer(value)) if *value == sig_flags) {
            acro.insert("SigFlags", Object::Integer(sig_flags));
            self.set_object(acro_id, Object::Dictionary(acro));
        }
        Ok(field_id)
    }
}
