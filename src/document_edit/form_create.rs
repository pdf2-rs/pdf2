//! Authoring new text form fields with generated appearances and shared
//! helpers for checkbox, radio and choice field creation (§12.7.2, §12.7.3,
//! §12.7.4).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_create::TextFieldSpec;
use crate::forms::{Field, FieldKind, FieldValue, Widget};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;

const MAX_FORM_FIELDS: usize = 4096;

pub(super) fn pdf_string(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

pub(super) fn validate_field_name(name: &str) -> Result<String> {
    if name.is_empty() {
        return Err(Error::form("a new field name must not be empty"));
    }
    if name.contains('.') {
        return Err(Error::form(
            "a new field name is a single partial name and must not contain `.`",
        ));
    }
    crate::caps::check_text(name)?;
    Ok(String::from(name))
}

pub(super) fn validate_export_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::form("a button export state must not be empty"));
    }
    if name == "Off" {
        return Err(Error::form(
            "a button export state must not be `Off`, which is the off state",
        ));
    }
    if name.len() > crate::caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a button export state",
            limit: crate::caps::MAX_TEXT_BYTES,
        });
    }
    if name.bytes().any(|byte| {
        byte.is_ascii_whitespace()
            || matches!(
                byte,
                b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%' | b'#'
            )
    }) {
        return Err(Error::form(
            "a button export state must not contain whitespace or PDF name delimiters",
        ));
    }
    Ok(())
}

pub(super) fn validate_field_rect(rect: Rect) -> Result<Rect> {
    if ![rect.x0, rect.y0, rect.x1, rect.y1]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err(Error::malformed("form widget coordinates must be finite"));
    }
    let rect = Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
    if !rect.width().is_finite()
        || !rect.height().is_finite()
        || rect.width() <= 0.0
        || rect.height() <= 0.0
    {
        return Err(Error::malformed(
            "form widget rectangle must have finite positive width and height",
        ));
    }
    Ok(rect)
}

pub(super) fn rect_object(rect: Rect) -> Object {
    Object::Array(vec![
        Object::Real(rect.x0),
        Object::Real(rect.y0),
        Object::Real(rect.x1),
        Object::Real(rect.y1),
    ])
}

fn helvetica_font() -> Object {
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type1"));
    font.insert("BaseFont", Object::name("Helvetica"));
    font.insert("Encoding", Object::name("WinAnsiEncoding"));
    Object::Dictionary(font)
}

fn dictionary_entry(
    edit: &MutableDocument,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<Dictionary>> {
    match dict.get(key) {
        None | Some(Object::Null) => Ok(None),
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(inner)) => Ok(Some(inner)),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed(
                "an /AcroForm delta entry must be a dictionary",
            )),
        },
    }
}

fn add_default_resources(edit: &MutableDocument, acro: &mut Dictionary) -> Result<()> {
    if let Some(mut dr) = dictionary_entry(edit, acro, b"DR")? {
        let mut fonts = dictionary_entry(edit, &dr, b"Font")?.unwrap_or_default();
        if !fonts.contains_key(b"Helv") {
            fonts.insert("Helv", helvetica_font());
        }
        dr.insert("Font", Object::Dictionary(fonts));
        acro.insert("DR", Object::Dictionary(dr));
    } else if !acro.contains_key(b"DR") {
        let mut fonts = Dictionary::new();
        fonts.insert("Helv", helvetica_font());
        let mut dr = Dictionary::new();
        dr.insert("Font", Object::Dictionary(fonts));
        acro.insert("DR", Object::Dictionary(dr));
    }
    if !acro.contains_key(b"DA") {
        acro.insert("DA", pdf_string("/Helv 12 Tf 0 g")?);
    }
    Ok(())
}

/// Reach the catalog's `/AcroForm`, creating an indirect one when absent or
/// direct, and ensure `/DR /Font /Helv` and `/DA` exist for generated
/// appearances.
pub(super) fn ensure_acro_form(edit: &mut MutableDocument) -> Result<(ObjectId, Dictionary)> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let mut catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    let (id, mut acro) = match catalog.get(b"AcroForm").cloned() {
        Some(Object::Reference(id)) => {
            let dict = edit
                .get_object(id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("/AcroForm is not a dictionary"))?;
            (id, dict)
        }
        Some(Object::Null) | None => {
            let id = edit.try_add_object(Object::Dictionary(Dictionary::new()))?;
            catalog.insert("AcroForm", Object::Reference(id));
            edit.set_object(root_id, Object::Dictionary(catalog));
            (id, Dictionary::new())
        }
        Some(other) => {
            let dict = match edit.resolve(Some(&other))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(Object::Null) | None => Dictionary::new(),
                _ => return Err(Error::malformed("/AcroForm is not a dictionary")),
            };
            let id = edit.try_add_object(Object::Dictionary(dict.clone()))?;
            catalog.insert("AcroForm", Object::Reference(id));
            edit.set_object(root_id, Object::Dictionary(catalog));
            (id, dict)
        }
    };
    add_default_resources(edit, &mut acro)?;
    edit.set_object(id, Object::Dictionary(acro.clone()));
    Ok((id, acro))
}

pub(super) fn acro_fields(edit: &MutableDocument, acro: &Dictionary) -> Result<Vec<Object>> {
    match acro.get(b"Fields") {
        None | Some(Object::Null) => Ok(Vec::new()),
        Some(Object::Array(items)) => {
            if items.len() > MAX_FORM_FIELDS {
                return Err(Error::TooMany {
                    what: "/AcroForm /Fields entries",
                    limit: MAX_FORM_FIELDS,
                });
            }
            Ok(items.clone())
        }
        Some(Object::Reference(id)) => match edit.get_object(*id)? {
            Object::Array(items) => {
                if items.len() > MAX_FORM_FIELDS {
                    return Err(Error::TooMany {
                        what: "/AcroForm /Fields entries",
                        limit: MAX_FORM_FIELDS,
                    });
                }
                Ok(items)
            }
            Object::Null => Ok(Vec::new()),
            _ => Err(Error::malformed("/AcroForm /Fields must be an array")),
        },
        Some(_) => Err(Error::malformed("/AcroForm /Fields must be an array")),
    }
}

pub(super) fn check_new_field_name(
    edit: &MutableDocument,
    acro: &Dictionary,
    name: &str,
) -> Result<()> {
    for field in crate::forms::fields(edit.base())? {
        if field.name == name {
            return Err(Error::form(format!(
                "a field named `{name}` already exists"
            )));
        }
    }
    for entry in acro_fields(edit, acro)? {
        let Some(Object::Dictionary(dict)) = edit.resolve(Some(&entry))? else {
            continue;
        };
        let Some(value) = dict.get(b"T") else {
            continue;
        };
        let existing = match edit.resolve(Some(value))? {
            Some(Object::String(string)) => crate::caps::text(&string)?,
            Some(Object::Name(bytes)) => crate::caps::bytes(&bytes)?,
            _ => continue,
        };
        if existing == name {
            return Err(Error::form(format!(
                "a field named `{name}` already exists"
            )));
        }
    }
    Ok(())
}

pub(super) fn append_field_to_acro_form(
    edit: &mut MutableDocument,
    acro_id: ObjectId,
    acro: &mut Dictionary,
    field_id: ObjectId,
) -> Result<()> {
    let mut items = acro_fields(edit, acro)?;
    if items.len() >= MAX_FORM_FIELDS {
        return Err(Error::TooMany {
            what: "/AcroForm /Fields entries",
            limit: MAX_FORM_FIELDS,
        });
    }
    items.push(Object::Reference(field_id));
    match acro.get(b"Fields").cloned() {
        Some(Object::Reference(array_id)) => {
            edit.set_object(array_id, Object::Array(items));
        }
        _ => {
            acro.insert("Fields", Object::Array(items));
        }
    }
    edit.set_object(acro_id, Object::Dictionary(acro.clone()));
    Ok(())
}

pub(super) fn push_page_annotation(
    edit: &mut MutableDocument,
    page_id: ObjectId,
    annotation_id: ObjectId,
) -> Result<()> {
    let page_dict = edit
        .get_object(page_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
    let mut items = edit.page_annotations(&page_dict)?;
    if items.len() >= MAX_FORM_FIELDS {
        return Err(Error::TooMany {
            what: "page annotation entries",
            limit: MAX_FORM_FIELDS,
        });
    }
    items.push(Object::Reference(annotation_id));
    let mut page_dict = page_dict;
    page_dict.insert("Annots", Object::Array(items));
    edit.set_object(page_id, Object::Dictionary(page_dict));
    Ok(())
}

pub(super) fn editable_page(
    edit: &MutableDocument,
    page_index: usize,
) -> Result<(ObjectId, Dictionary)> {
    let page = edit.page(page_index)?;
    let page_id = page
        .id
        .ok_or_else(|| Error::malformed("a direct page has no object for a form widget"))?;
    let dict = edit
        .get_object(page_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
    Ok((page_id, dict))
}

impl MutableDocument {
    /// Add a text field widget to `page_index` with a generated `/AP /N`
    /// appearance (§12.7.4.3).
    ///
    /// The field is a single indirect dictionary carrying both the field
    /// entries (`/FT /Tx`, `/T`, `/V`, `/Ff`, `/DA`, `/MaxLen`, `/TU`) and the
    /// widget entries (`/Subtype /Widget`, `/Rect`, `/P`). It is appended to
    /// the catalog's `/AcroForm /Fields` and the page's `/Annots`; a missing
    /// `/AcroForm` is created with `/DR /Font /Helv` and `/DA`. Names must be
    /// non-empty partial names without `.`, unique among the document's
    /// fields, and every string is capped; a refused field leaves the overlay
    /// unchanged.
    pub fn add_text_field(
        &mut self,
        page_index: usize,
        rect: Rect,
        spec: &TextFieldSpec,
    ) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_text_field_inner(page_index, rect, spec))
    }

    fn add_text_field_inner(
        &mut self,
        page_index: usize,
        rect: Rect,
        spec: &TextFieldSpec,
    ) -> Result<ObjectId> {
        let name = validate_field_name(&spec.name)?;
        let rect = validate_field_rect(rect)?;
        if let Some(value) = &spec.value {
            crate::caps::check_text(value)?;
        }
        if let Some(tooltip) = &spec.tooltip {
            crate::caps::check_text(tooltip)?;
        }
        if let Some(da) = &spec.default_appearance {
            crate::caps::check_text(da)?;
        }
        if let Some(max_length) = spec.max_length
            && max_length <= 0
        {
            return Err(Error::form("a text field /MaxLen must be positive"));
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
        if spec.multiline {
            flags |= 1 << 12;
        }
        if spec.password {
            flags |= 1 << 13;
        }
        let da = spec
            .default_appearance
            .clone()
            .unwrap_or_else(|| String::from("/Helv 12 Tf 0 g"));
        let value = spec.value.clone().unwrap_or_default();
        let mut dict = Dictionary::new();
        dict.insert("Type", Object::name("Annot"));
        dict.insert("Subtype", Object::name("Widget"));
        dict.insert("FT", Object::name("Tx"));
        dict.insert("T", pdf_string(&name)?);
        dict.insert("Rect", rect_object(rect));
        dict.insert("P", Object::Reference(page_id));
        dict.insert("F", Object::Integer(4));
        dict.insert("DA", pdf_string(&da)?);
        dict.insert("Q", Object::Integer(0));
        dict.insert("V", pdf_string(&value)?);
        if flags != 0 {
            dict.insert("Ff", Object::Integer(flags));
        }
        if let Some(max_length) = spec.max_length {
            dict.insert("MaxLen", Object::Integer(max_length));
        }
        if let Some(tooltip) = &spec.tooltip {
            dict.insert("TU", pdf_string(tooltip)?);
        }
        let field_id = self.try_add_object(Object::Dictionary(dict))?;
        let field = Field {
            name,
            kind: FieldKind::Text,
            value: Some(FieldValue::Text(value.clone())),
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
        if !self.paint_field_appearance(&field, &[value])? {
            return Err(Error::form(
                "the text field appearance could not be generated",
            ));
        }
        push_page_annotation(self, page_id, field_id)?;
        append_field_to_acro_form(self, acro_id, &mut acro, field_id)?;
        Ok(field_id)
    }
}
