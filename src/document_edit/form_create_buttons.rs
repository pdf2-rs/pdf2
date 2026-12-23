//! Authoring new checkbox and radio button form fields with generated
//! `/AP /N` state appearances (§12.7.2, §12.7.4.2).

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::annotation_appearance::form_stream;
use super::form_create::{
    append_field_to_acro_form, check_new_field_name, editable_page, ensure_acro_form,
    push_page_annotation, rect_object, validate_export_name, validate_field_name,
    validate_field_rect,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_create::{CheckboxFieldSpec, RadioGroupSpec};
use crate::object::{Dictionary, Object, ObjectId};

fn box_content(width: f64, height: f64, checked: bool) -> Vec<u8> {
    let line = (width.min(height) * 0.08).clamp(0.75, 2.5);
    let inset = line / 2.0;
    let mut out = format!(
        "q\n1 1 1 rg\n0 0 {width:.4} {height:.4} re f\n0 0 0 RG\n{line:.4} w\n{inset:.4} {inset:.4} {:.4} {:.4} re S\n",
        width - 2.0 * inset,
        height - 2.0 * inset
    )
    .into_bytes();
    if checked {
        out.extend_from_slice(
            format!(
                "{line:.4} w\n{:.4} {:.4} m\n{:.4} {:.4} l\n{:.4} {:.4} l\nS\n",
                width * 0.22,
                height * 0.52,
                width * 0.42,
                height * 0.30,
                width * 0.78,
                height * 0.74
            )
            .as_bytes(),
        );
    }
    out.extend_from_slice(b"Q\n");
    out
}

fn circle_path(cx: f64, cy: f64, radius: f64) -> String {
    let k = radius * 0.552_284_75;
    format!(
        "{:.4} {:.4} m\n\
         {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\n\
         {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\n\
         {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\n\
         {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\n",
        cx + radius,
        cy,
        cx + radius,
        cy + k,
        cx + k,
        cy + radius,
        cx,
        cy + radius,
        cx - k,
        cy + radius,
        cx - radius,
        cy + k,
        cx - radius,
        cy,
        cx - radius,
        cy - k,
        cx - k,
        cy - radius,
        cx,
        cy - radius,
        cx + k,
        cy - radius,
        cx + radius,
        cy - k,
        cx + radius,
        cy,
    )
}

fn radio_content(width: f64, height: f64, checked: bool) -> Vec<u8> {
    let line = (width.min(height) * 0.08).clamp(0.75, 2.5);
    let radius = (width.min(height) * 0.5 - line).max(0.5);
    let (cx, cy) = (width * 0.5, height * 0.5);
    let path = circle_path(cx, cy, radius);
    let mut out = String::from("q\n1 1 1 rg\n");
    out.push_str(&path);
    out.push_str("f\n0 0 0 RG\n");
    out.push_str(&format!("{line:.4} w\n{path}S\n"));
    if checked {
        out.push_str("0 g\n");
        out.push_str(&circle_path(cx, cy, radius * 0.45));
        out.push_str("f\n");
    }
    out.push_str("Q\n");
    out.into_bytes()
}

impl MutableDocument {
    /// Add a checkbox field widget to `page_index` with generated `/Off` and
    /// export-state appearances (§12.7.4.2).
    ///
    /// The field dictionary is also its widget dictionary, carrying `/FT
    /// /Btn`, `/T`, `/V` and `/AS`, `/AP /N` with `/Off` and `export_value`
    /// states, and `/MK` defaults. It is registered in `/AcroForm /Fields`
    /// and the page `/Annots`; refusals leave the overlay unchanged.
    pub fn add_checkbox_field(
        &mut self,
        page_index: usize,
        rect: crate::Rect,
        spec: &CheckboxFieldSpec,
    ) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_checkbox_field_inner(page_index, rect, spec))
    }

    fn add_checkbox_field_inner(
        &mut self,
        page_index: usize,
        rect: crate::Rect,
        spec: &CheckboxFieldSpec,
    ) -> Result<ObjectId> {
        let name = validate_field_name(&spec.name)?;
        validate_export_name(&spec.export_value)?;
        let rect = validate_field_rect(rect)?;
        if let Some(tooltip) = &spec.tooltip {
            crate::caps::check_text(tooltip)?;
        }
        let (page_id, _page) = editable_page(self, page_index)?;
        let (acro_id, mut acro) = ensure_acro_form(self)?;
        check_new_field_name(self, &acro, &name)?;
        let (width, height) = (rect.width(), rect.height());
        let off = form_stream(
            width,
            height,
            box_content(width, height, false),
            Dictionary::new(),
        )?;
        let off_id = self.try_add_object(Object::Stream(off))?;
        let on = form_stream(
            width,
            height,
            box_content(width, height, true),
            Dictionary::new(),
        )?;
        let on_id = self.try_add_object(Object::Stream(on))?;
        let mut states = Dictionary::new();
        states.insert("Off", Object::Reference(off_id));
        states.insert(
            spec.export_value.as_bytes().to_vec(),
            Object::Reference(on_id),
        );
        let mut ap = Dictionary::new();
        ap.insert("N", Object::Dictionary(states));
        let mut flags = 0_i64;
        if spec.read_only {
            flags |= 1;
        }
        if spec.required {
            flags |= 2;
        }
        let state = if spec.checked {
            spec.export_value.as_str()
        } else {
            "Off"
        };
        let mut dict = Dictionary::new();
        dict.insert("Type", Object::name("Annot"));
        dict.insert("Subtype", Object::name("Widget"));
        dict.insert("FT", Object::name("Btn"));
        dict.insert("T", super::form_create::pdf_string(&name)?);
        dict.insert("Rect", rect_object(rect));
        dict.insert("P", Object::Reference(page_id));
        dict.insert("F", Object::Integer(4));
        if flags != 0 {
            dict.insert("Ff", Object::Integer(flags));
        }
        dict.insert("V", Object::name(state));
        dict.insert("AS", Object::name(state));
        dict.insert("AP", Object::Dictionary(ap));
        if let Some(tooltip) = &spec.tooltip {
            dict.insert("TU", super::form_create::pdf_string(tooltip)?);
        }
        let field_id = self.try_add_object(Object::Dictionary(dict))?;
        push_page_annotation(self, page_id, field_id)?;
        append_field_to_acro_form(self, acro_id, &mut acro, field_id)?;
        Ok(field_id)
    }

    /// Add a radio button group to `page_index` (§12.7.4.2).
    ///
    /// The group is a parent `/FT /Btn` field with the Radio flag
    /// (`/Ff` bit 17) and one `/Kids` widget per option, each carrying
    /// `/Off` and its own export state in `/AP /N`. `/V` and the widgets' `/AS`
    /// name the selected export value, or `/Off` when nothing is selected.
    /// Every option rectangle must be valid, export names unique and not
    /// `Off`, and the selection must name an option; refusals leave the
    /// overlay unchanged.
    pub fn add_radio_group(
        &mut self,
        page_index: usize,
        spec: &RadioGroupSpec,
    ) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_radio_group_inner(page_index, spec))
    }

    fn add_radio_group_inner(
        &mut self,
        page_index: usize,
        spec: &RadioGroupSpec,
    ) -> Result<ObjectId> {
        let name = validate_field_name(&spec.name)?;
        if spec.options.is_empty() {
            return Err(Error::form(
                "a radio button group must have at least one option",
            ));
        }
        if spec.options.len() > 4096 {
            return Err(Error::TooMany {
                what: "radio button group options",
                limit: 4096,
            });
        }
        if let Some(tooltip) = &spec.tooltip {
            crate::caps::check_text(tooltip)?;
        }
        let mut seen: Vec<&str> = Vec::with_capacity(spec.options.len());
        let mut rects = Vec::with_capacity(spec.options.len());
        for option in &spec.options {
            validate_export_name(&option.export_value)?;
            if seen.contains(&option.export_value.as_str()) {
                return Err(Error::form(format!(
                    "radio group `{name}` repeats export state `{}`",
                    option.export_value
                )));
            }
            seen.push(option.export_value.as_str());
            rects.push(validate_field_rect(option.rect)?);
        }
        let selected = match spec.selected.as_deref() {
            None | Some("Off") => "Off".to_owned(),
            Some(value) => {
                if !seen.contains(&value) {
                    return Err(Error::form(format!(
                        "radio group `{name}` has no option `{value}`"
                    )));
                }
                String::from(value)
            }
        };
        let (page_id, _page) = editable_page(self, page_index)?;
        let (acro_id, mut acro) = ensure_acro_form(self)?;
        check_new_field_name(self, &acro, &name)?;
        let mut flags = 1 << 16;
        if spec.read_only {
            flags |= 1;
        }
        if spec.required {
            flags |= 2;
        }
        let mut parent = Dictionary::new();
        parent.insert("FT", Object::name("Btn"));
        parent.insert("Ff", Object::Integer(flags));
        parent.insert("T", super::form_create::pdf_string(&name)?);
        parent.insert("V", Object::name(selected.as_str()));
        if let Some(tooltip) = &spec.tooltip {
            parent.insert("TU", super::form_create::pdf_string(tooltip)?);
        }
        let parent_id = self.try_add_object(Object::Dictionary(parent.clone()))?;
        let mut kids = Vec::with_capacity(spec.options.len());
        for (option, rect) in spec.options.iter().zip(rects) {
            let (width, height) = (rect.width(), rect.height());
            let off = form_stream(
                width,
                height,
                radio_content(width, height, false),
                Dictionary::new(),
            )?;
            let off_id = self.try_add_object(Object::Stream(off))?;
            let on = form_stream(
                width,
                height,
                radio_content(width, height, true),
                Dictionary::new(),
            )?;
            let on_id = self.try_add_object(Object::Stream(on))?;
            let mut states = Dictionary::new();
            states.insert("Off", Object::Reference(off_id));
            states.insert(
                option.export_value.as_bytes().to_vec(),
                Object::Reference(on_id),
            );
            let mut ap = Dictionary::new();
            ap.insert("N", Object::Dictionary(states));
            let state = if selected == option.export_value {
                option.export_value.as_str()
            } else {
                "Off"
            };
            let mut widget = Dictionary::new();
            widget.insert("Type", Object::name("Annot"));
            widget.insert("Subtype", Object::name("Widget"));
            widget.insert("Parent", Object::Reference(parent_id));
            widget.insert("Rect", rect_object(rect));
            widget.insert("P", Object::Reference(page_id));
            widget.insert("F", Object::Integer(4));
            widget.insert("AS", Object::name(state));
            widget.insert("AP", Object::Dictionary(ap));
            let widget_id = self.try_add_object(Object::Dictionary(widget))?;
            push_page_annotation(self, page_id, widget_id)?;
            kids.push(Object::Reference(widget_id));
        }
        parent.insert("Kids", Object::Array(kids));
        self.set_object(parent_id, Object::Dictionary(parent));
        append_field_to_acro_form(self, acro_id, &mut acro, parent_id)?;
        Ok(parent_id)
    }
}
