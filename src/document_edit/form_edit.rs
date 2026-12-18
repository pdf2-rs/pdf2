//! Form-field flag write helpers for the editing overlay.

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;
use alloc::format;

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
}
