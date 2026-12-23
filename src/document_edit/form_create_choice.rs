//! Authoring new choice form fields with generated appearances (§12.7.4.4).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::form_create::{
    append_field_to_acro_form, check_new_field_name, editable_page, ensure_acro_form, pdf_string,
    push_page_annotation, rect_object, validate_field_name, validate_field_rect,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_create::ChoiceFieldSpec;
use crate::forms::{ChoiceOption, Field, FieldKind, FieldValue, Widget};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

const MAX_FORM_FIELDS: usize = 4096;

fn validate_choice_options(name: &str, options: &[ChoiceOption]) -> Result<Vec<Object>> {
    if options.is_empty() {
        return Err(Error::form(format!(
            "choice field `{name}` must have at least one option"
        )));
    }
    if options.len() > MAX_FORM_FIELDS {
        return Err(Error::TooMany {
            what: "choice field options",
            limit: MAX_FORM_FIELDS,
        });
    }
    let mut seen = Vec::with_capacity(options.len());
    let mut encoded = Vec::with_capacity(options.len());
    for option in options {
        if option.export.is_empty() {
            return Err(Error::form(format!(
                "choice field `{name}` has an empty option export value"
            )));
        }
        if option.display.is_empty() {
            return Err(Error::form(format!(
                "choice field `{name}` has an empty option display string"
            )));
        }
        crate::caps::check_text(&option.export)?;
        crate::caps::check_text(&option.display)?;
        if seen.iter().any(|existing| existing == &option.export) {
            return Err(Error::form(format!(
                "choice field `{name}` repeats option `{}`",
                option.export
            )));
        }
        seen.push(option.export.clone());
        if option.export == option.display {
            encoded.push(pdf_string(&option.export)?);
        } else {
            encoded.push(Object::Array(vec![
                pdf_string(&option.export)?,
                pdf_string(&option.display)?,
            ]));
        }
    }
    Ok(encoded)
}

impl MutableDocument {
    /// Add a choice field widget to `page_index` with `/Opt`, `/V`, `/I` and a
    /// generated `/AP /N` appearance (§12.7.4.4).
    ///
    /// Options must be non-empty with unique non-empty export and display
    /// strings; selections must match an option unless the field is an
    /// editable combo box, more than one selection requires MultiSelect, and
    /// `editable` requires `combo`. The field dictionary and widget entries
    /// are merged and registered like
    /// [`add_text_field`](Self::add_text_field); refusals leave the overlay
    /// unchanged.
    pub fn add_choice_field(
        &mut self,
        page_index: usize,
        rect: Rect,
        spec: &ChoiceFieldSpec,
    ) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_choice_field_inner(page_index, rect, spec))
    }

    fn add_choice_field_inner(
        &mut self,
        page_index: usize,
        rect: Rect,
        spec: &ChoiceFieldSpec,
    ) -> Result<ObjectId> {
        let name = validate_field_name(&spec.name)?;
        let rect = validate_field_rect(rect)?;
        if let Some(tooltip) = &spec.tooltip {
            crate::caps::check_text(tooltip)?;
        }
        if let Some(da) = &spec.default_appearance {
            crate::caps::check_text(da)?;
        }
        if spec.editable && !spec.combo {
            return Err(Error::form(
                "an editable choice field must also be a combo box",
            ));
        }
        if spec.selected.len() > 1 && !spec.multi_select {
            return Err(Error::form(
                "a multiple choice selection requires /Ff MultiSelect",
            ));
        }
        let options = validate_choice_options(&name, &spec.options)?;
        let (page_id, _page) = editable_page(self, page_index)?;
        let (acro_id, mut acro) = ensure_acro_form(self)?;
        check_new_field_name(self, &acro, &name)?;
        let mut exports: Vec<String> = Vec::new();
        let mut indices: Vec<Object> = Vec::new();
        let mut displays: Vec<String> = Vec::new();
        for raw in &spec.selected {
            crate::caps::check_text(raw)?;
            if let Some((index, option)) = spec
                .options
                .iter()
                .enumerate()
                .find(|(_, option)| option.export == *raw || option.display == *raw)
            {
                if !exports.contains(&option.export) {
                    exports.push(option.export.clone());
                    indices.push(Object::Integer(index as i64));
                    displays.push(option.display.clone());
                }
            } else if spec.editable && spec.selected.len() <= 1 {
                if !exports.contains(raw) {
                    exports.push(raw.clone());
                    displays.push(raw.clone());
                }
            } else {
                return Err(Error::form(format!(
                    "choice field `{name}` has no option `{raw}`"
                )));
            }
        }
        indices.sort_by_key(|item| match item {
            Object::Integer(index) => *index,
            _ => i64::MAX,
        });
        let mut flags = 0_i64;
        if spec.read_only {
            flags |= 1;
        }
        if spec.required {
            flags |= 2;
        }
        if spec.combo {
            flags |= 1 << 17;
        }
        if spec.editable {
            flags |= 1 << 18;
        }
        if spec.multi_select {
            flags |= 1 << 21;
        }
        let da = spec
            .default_appearance
            .clone()
            .unwrap_or_else(|| String::from("/Helv 12 Tf 0 g"));
        let value = if spec.multi_select {
            let mut items = Vec::with_capacity(exports.len());
            for export in &exports {
                items.push(pdf_string(export)?);
            }
            Object::Array(items)
        } else {
            pdf_string(exports.first().map_or("", String::as_str))?
        };
        let mut dict = Dictionary::new();
        dict.insert("Type", Object::name("Annot"));
        dict.insert("Subtype", Object::name("Widget"));
        dict.insert("FT", Object::name("Ch"));
        dict.insert("T", pdf_string(&name)?);
        dict.insert("Rect", rect_object(rect));
        dict.insert("P", Object::Reference(page_id));
        dict.insert("F", Object::Integer(4));
        dict.insert("DA", pdf_string(&da)?);
        dict.insert("Q", Object::Integer(0));
        dict.insert("Opt", Object::Array(options));
        dict.insert("V", value);
        dict.insert("I", Object::Array(indices));
        if flags != 0 {
            dict.insert("Ff", Object::Integer(flags));
        }
        if let Some(tooltip) = &spec.tooltip {
            dict.insert("TU", pdf_string(tooltip)?);
        }
        let field_id = self.try_add_object(Object::Dictionary(dict))?;
        let field = Field {
            name,
            kind: FieldKind::Choice,
            value: Some(FieldValue::Text(
                exports.first().cloned().unwrap_or_default(),
            )),
            default: None,
            flags,
            default_appearance: Some(da),
            quadding: 0,
            ids: vec![field_id],
            widgets: vec![Widget {
                dict: Dictionary::new(),
                id: Some(field_id),
                rect,
            }],
        };
        if !self.paint_field_appearance(&field, &displays)? {
            return Err(Error::form(
                "the choice field appearance could not be generated",
            ));
        }
        push_page_annotation(self, page_id, field_id)?;
        append_field_to_acro_form(self, acro_id, &mut acro, field_id)?;
        Ok(field_id)
    }
}
