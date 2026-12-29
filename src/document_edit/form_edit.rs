//! Form-field flag write helpers for the editing overlay.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::forms::{FieldKind, FieldValue};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

impl MutableDocument {
    /// Set or clear `/Ff` bit 14 (password) on a text field, preserving every
    /// other flag bit.
    pub fn set_field_password(&mut self, name: &str, password: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 13, password)
    }

    /// Set or clear `/Ff` bit 19 (editable combo box) on a choice field.
    pub fn set_field_editable(&mut self, name: &str, editable: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 18, editable)
    }

    /// Set or clear `/Ff` bit 22 (multi-select) on a choice field.
    pub fn set_field_multi_select(&mut self, name: &str, multi_select: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 21, multi_select)
    }

    /// Set or clear `/Ff` bit 22 (file-select) on a text field.
    pub fn set_field_file_select(&mut self, name: &str, on: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 20, on)
    }

    /// Set or clear `/Ff` bit 24 (do not spell check) on a text field.
    pub fn set_field_do_not_spell_check(&mut self, name: &str, on: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 22, on)
    }

    /// Set or clear `/Ff` bit 25 (do not scroll) on a text field.
    pub fn set_field_do_not_scroll(&mut self, name: &str, on: bool) -> Result<()> {
        self.set_field_flag(name, 1 << 23, on)
    }

    /// Set or clear the `/AcroForm /DA` default appearance string.
    pub fn set_form_default_appearance(&mut self, da: Option<&str>) -> Result<()> {
        if let Some(text) = da {
            crate::caps::check_text(text)?;
        }
        let (acro_id, mut acro) = editable_acro_form(self)?;
        match da {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                acro.insert("DA", Object::String(string));
            }
            None => {
                acro.remove(b"DA");
            }
        }
        self.set_object(acro_id, Object::Dictionary(acro));
        Ok(())
    }

    /// Set or clear the `/AcroForm /Q` default quadding (0 left, 1 centre, 2 right).
    pub fn set_form_default_quadding(&mut self, quadding: Option<i32>) -> Result<()> {
        if let Some(value) = quadding
            && !(0..=2).contains(&value)
        {
            return Err(Error::malformed("/AcroForm /Q must be 0, 1 or 2"));
        }
        let (acro_id, mut acro) = editable_acro_form(self)?;
        match quadding {
            Some(value) => {
                acro.insert("Q", Object::Integer(i64::from(value)));
            }
            None => {
                acro.remove(b"Q");
            }
        }
        self.set_object(acro_id, Object::Dictionary(acro));
        Ok(())
    }

    /// Set or clear a field's `/MaxLen` limit on the field dictionary.
    pub fn set_field_max_length(&mut self, name: &str, max_length: Option<i64>) -> Result<()> {
        if let Some(value) = max_length
            && value <= 0
        {
            return Err(Error::malformed("field /MaxLen must be positive"));
        }
        let fields = crate::forms::fields(self.base())?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match max_length {
            Some(value) => {
                dict.insert("MaxLen", Object::Integer(value));
            }
            None => {
                dict.remove(b"MaxLen");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear a field's `/Q` quadding (0 left, 1 centre, 2 right).
    pub fn set_field_quadding(&mut self, name: &str, quadding: Option<i32>) -> Result<()> {
        if let Some(value) = quadding
            && !(0..=2).contains(&value)
        {
            return Err(Error::malformed("field /Q must be 0, 1 or 2"));
        }
        let fields = crate::forms::fields(self.base())?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match quadding {
            Some(value) => {
                dict.insert("Q", Object::Integer(i64::from(value)));
            }
            None => {
                dict.remove(b"Q");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear a field's `/DA` default appearance string.
    ///
    /// A present string is capped at the reader's text limit and refused
    /// before the field changes.
    pub fn set_field_default_appearance(&mut self, name: &str, da: Option<&str>) -> Result<()> {
        if let Some(text) = da {
            crate::caps::check_text(text)?;
        }
        let fields = crate::forms::fields(self.base())?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match da {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert("DA", Object::String(string));
            }
            None => {
                dict.remove(b"DA");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set `/AcroForm /SigFlags` (bit 1 signatures exist, bit 2 append only).
    pub fn set_form_signature_flags(&mut self, flags: i32) -> Result<()> {
        if !(0..=3).contains(&flags) {
            return Err(Error::malformed("/SigFlags must be 0, 1, 2 or 3"));
        }
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let catalog = self.get_object(root_id)?;
        let acro_id = match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("the catalog has no indirect /AcroForm")),
        };
        let mut acro = self
            .get_object(acro_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("/AcroForm is not a dictionary"))?;
        acro.insert("SigFlags", Object::Integer(i64::from(flags)));
        self.set_object(acro_id, Object::Dictionary(acro));
        Ok(())
    }

    /// Select one or more options of a choice field by fully-qualified name
    /// (12.7.4.4).
    ///
    /// The field must be a choice carrying `/Opt`; a read-only field is
    /// refused, more than one selection requires `/Ff` MultiSelect, and a
    /// value matching no option is refused unless the field is an editable
    /// combo. Selection can name an option's export value or display string.
    ///
    /// Writes `/V` (a string for single-select, an array of strings when
    /// MultiSelect is set) and `/I` (the zero-based `/Opt` indices in
    /// ascending order), regenerates the widget `/AP /N` appearances when
    /// possible, and sets or clears `/AcroForm /NeedAppearances` accordingly.
    pub fn set_choice(&mut self, name: &str, selected: &[&str]) -> Result<()> {
        self.set_choice_with_need_appearances(name, selected, None)
    }

    /// Select choice options with an explicit `/NeedAppearances` preference.
    ///
    /// `need_appearances` behaves like [`set_text`](Self::set_text): `None`
    /// regenerates appearances when possible and only asks the viewer when
    /// regeneration fails, `Some(true)` skips regeneration and sets
    /// `/AcroForm /NeedAppearances true`, and `Some(false)` requires
    /// regeneration and refuses a field whose appearance cannot be rebuilt.
    /// Every other rule of [`set_choice`](Self::set_choice) applies.
    pub fn set_choice_with_need_appearances(
        &mut self,
        name: &str,
        selected: &[&str],
        need_appearances: Option<bool>,
    ) -> Result<()> {
        self.atomic(|edit| {
            edit.set_choice_with_need_appearances_inner(name, selected, need_appearances)
        })
    }

    fn set_choice_with_need_appearances_inner(
        &mut self,
        name: &str,
        selected: &[&str],
        need_appearances: Option<bool>,
    ) -> Result<()> {
        let fields = crate::forms::fields(self.base())?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        match field.kind {
            FieldKind::Choice => {}
            FieldKind::Text => {
                return Err(Error::form(format!(
                    "field `{name}` is not a choice; use set_text"
                )));
            }
            FieldKind::Button => {
                return Err(Error::form(format!(
                    "field `{name}` is a button; use set_button"
                )));
            }
            FieldKind::Signature => {
                return Err(Error::form(format!(
                    "field `{name}` is a signature and cannot be filled"
                )));
            }
        }
        let field = self.overlay_field(field)?;
        if field.is_read_only() {
            return Err(Error::form(format!("field `{name}` is read-only")));
        }
        let Some(options) = self.choice_options_overlay(&field)? else {
            return Err(Error::form(format!("field `{name}` has no /Opt choices")));
        };
        let multi = field.is_multi_select();
        if selected.len() > 1 && !multi {
            return Err(Error::form(format!(
                "field `{name}` does not allow multiple selections"
            )));
        }
        let mut entries: Vec<(usize, String)> = Vec::new();
        for raw in selected {
            crate::caps::check_text(raw)?;
            let matched = options
                .iter()
                .enumerate()
                .find(|(_, option)| option.export == *raw || option.display == *raw)
                .map(|(index, option)| (index, option.export.clone()));
            let entry = match matched {
                Some(entry) => entry,
                None if field.is_editable() && selected.len() <= 1 => {
                    (usize::MAX, String::from(*raw))
                }
                None => {
                    return Err(Error::form(format!("field `{name}` has no option `{raw}`")));
                }
            };
            if !entries.iter().any(|(_, export)| export == &entry.1) {
                entries.push(entry);
            }
        }
        entries.sort_by_key(|(index, _)| *index);
        let exports: Vec<String> = entries.iter().map(|(_, export)| export.clone()).collect();
        let indices: Vec<Object> = entries
            .iter()
            .filter(|(index, _)| *index != usize::MAX)
            .map(|(index, _)| Object::Integer(i64::try_from(*index).unwrap_or(i64::MAX)))
            .collect();
        let regenerate = need_appearances != Some(true);
        let regenerated = if regenerate {
            self.regenerate_choice_appearance(&field, &exports)?
        } else {
            false
        };
        if regenerate && !regenerated && need_appearances == Some(false) {
            return Err(Error::form(format!(
                "field `{name}` cannot regenerate its appearance"
            )));
        }
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        let value = if multi {
            Object::Array(exports.iter().map(|value| pdf_string(value)).collect())
        } else {
            pdf_string(exports.first().map_or("", String::as_str))
        };
        dict.insert("V", value);
        dict.insert("I", Object::Array(indices));
        self.set_object(id, Object::Dictionary(dict));
        let need = match need_appearances {
            Some(true) => true,
            Some(false) => false,
            None => !regenerated,
        };
        if need {
            self.set_need_appearances(true)?;
        } else if regenerated {
            self.clear_need_appearances()?;
        }
        Ok(())
    }

    /// Regenerate the `/AP /N` Form XObject appearance of every text and
    /// choice field from the field's current `/V`, `/DA`, `/Q` and widget
    /// `/Rect`.
    ///
    /// A text field's `/DA` falls back to Helvetica 12 when absent, and choice
    /// selections draw their `/Opt` display strings. Fields without widgets
    /// are skipped. If every field with widgets regenerates, an existing
    /// `/AcroForm /NeedAppearances true` is cleared; otherwise it is set so a
    /// viewer still draws what could not be generated.
    pub fn regenerate_form_appearances(&mut self) -> Result<()> {
        self.atomic(|edit| edit.regenerate_form_appearances_inner())
    }

    fn regenerate_form_appearances_inner(&mut self) -> Result<()> {
        let fields = crate::forms::fields(self.base())?;
        let mut attempted = false;
        let mut all_regenerated = true;
        for field in fields {
            let field = self.overlay_field(&field)?;
            if field.widgets.is_empty() {
                continue;
            }
            match field.kind {
                FieldKind::Text => {
                    attempted = true;
                    let value = match &field.value {
                        Some(FieldValue::Text(text)) => text.clone(),
                        _ => String::new(),
                    };
                    if !self.regenerate_text_appearance(&field, &value)? {
                        all_regenerated = false;
                    }
                }
                FieldKind::Choice => {
                    attempted = true;
                    let selected = self.choice_values_overlay(&field)?;
                    if !self.regenerate_choice_appearance(&field, &selected)? {
                        all_regenerated = false;
                    }
                }
                FieldKind::Button | FieldKind::Signature => {}
            }
        }
        if attempted {
            if all_regenerated {
                self.clear_need_appearances()?;
            } else {
                self.set_need_appearances(true)?;
            }
        }
        Ok(())
    }
}

fn pdf_string(text: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Object::String(string)
}

/// Reach the catalog's `/AcroForm` without adding default resources or `/DA`.
pub(super) fn editable_acro_form(edit: &mut MutableDocument) -> Result<(ObjectId, Dictionary)> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let mut catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    let (id, acro) = match catalog.get(b"AcroForm").cloned() {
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
            let dict = match ObjectSource::resolve(edit, Some(&other))? {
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
    Ok((id, acro))
}
