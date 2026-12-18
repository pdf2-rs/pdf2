//! Form-field flag write helpers for the editing overlay.

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};
use alloc::format;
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
    pub fn set_field_default_appearance(&mut self, name: &str, da: Option<&str>) -> Result<()> {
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
}
