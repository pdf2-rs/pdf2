//! Form-field flag write helpers for the editing overlay.

use crate::edit::MutableDocument;
use crate::error::Result;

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
}
