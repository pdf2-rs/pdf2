//! AcroForm field metadata authoring (§12.7.3, `/TU`, `/TM`, `/RV`, `/DS`).

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};
use alloc::format;
use alloc::vec::Vec;

impl MutableDocument {
    fn set_field_text_entry(&mut self, name: &str, key: &[u8], value: Option<&str>) -> Result<()> {
        if let Some(text) = value {
            crate::caps::check_text(text)?;
        }
        let fields = crate::forms::fields(self.base())?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict: Dictionary =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match value {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert(key.to_vec(), Object::String(string));
            }
            None => {
                dict.remove(key);
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear a field's `/TU` user tooltip (§12.7.3).
    pub fn set_field_tooltip(&mut self, name: &str, tooltip: Option<&str>) -> Result<()> {
        self.set_field_text_entry(name, b"TU", tooltip)
    }

    /// Set or clear a field's `/TM` mapping name (§12.7.3).
    pub fn set_field_mapping_name(&mut self, name: &str, mapping_name: Option<&str>) -> Result<()> {
        self.set_field_text_entry(name, b"TM", mapping_name)
    }

    /// Set or clear a field's `/RV` rich-text value (§12.7.3).
    pub fn set_field_rich_text(&mut self, name: &str, rich_text: Option<&str>) -> Result<()> {
        self.set_field_text_entry(name, b"RV", rich_text)
    }

    /// Set or clear a field's `/DS` default style string (§12.7.3).
    pub fn set_field_default_style(&mut self, name: &str, style: Option<&str>) -> Result<()> {
        self.set_field_text_entry(name, b"DS", style)
    }

    /// Set or clear a choice field's `/TI` first-visible-option index
    /// (Table 231).
    ///
    /// `/TI` applies only to choice fields and names the first visible option
    /// of a scrollable list box (default 0). It is a non-negative integer
    /// stored on the field dictionary itself, not inherited; `None` removes
    /// the entry while preserving unrelated keys. Unknown fields, non-choice
    /// fields and negative values are refused before the document is modified.
    pub fn set_choice_top_index(&mut self, name: &str, top_index: Option<i64>) -> Result<()> {
        if let Some(index) = top_index
            && index < 0
        {
            return Err(Error::malformed("choice field /TI must be non-negative"));
        }
        let fields = crate::forms::fields(self.base())?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        if field.kind != crate::forms::FieldKind::Choice {
            return Err(Error::form(format!("field `{name}` is not a choice field")));
        }
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict: Dictionary =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match top_index {
            Some(index) => {
                dict.insert("TI", Object::Integer(index));
            }
            None => {
                dict.remove(b"TI");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }
}
