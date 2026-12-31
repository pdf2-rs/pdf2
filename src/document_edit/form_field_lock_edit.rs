//! AcroForm field `/Lock` signature field lock dictionary authoring
//! (§12.7.3 Table 220, Table 233).

use alloc::format;
use alloc::vec::Vec;

use super::authoring_text::{name_object, text_object};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_authoring::MAX_FORM_AUTHORING_ENTRIES;
use crate::form_field_lock::{FIELD_LOCK_ACTIONS, FormFieldLock};
use crate::object::{Dictionary, Object};

fn lock_dictionary(lock: &FormFieldLock) -> Result<Object> {
    if !FIELD_LOCK_ACTIONS.contains(&lock.action.as_str()) {
        return Err(Error::malformed(
            "a field /Lock /Action must be All, Include or Exclude",
        ));
    }
    if lock.fields.len() > MAX_FORM_AUTHORING_ENTRIES {
        return Err(Error::TooMany {
            what: "a field /Lock /Fields array's entries",
            limit: MAX_FORM_AUTHORING_ENTRIES,
        });
    }
    if lock.action != "All" && lock.fields.is_empty() {
        return Err(Error::malformed(
            "a field /Lock with /Action /Include or /Exclude requires a non-empty /Fields array",
        ));
    }
    let mut fields = Vec::with_capacity(lock.fields.len());
    for name in &lock.fields {
        fields.push(text_object(name)?);
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Lock"));
    dict.insert(
        "Action",
        name_object(
            &lock.action,
            "a field /Lock /Action must be All, Include or Exclude",
        )?,
    );
    if lock.action != "All" || !fields.is_empty() {
        dict.insert("Fields", Object::Array(fields));
    }
    if let Some(permissions) = lock.permissions {
        dict.insert("P", Object::Integer(permissions));
    }
    Ok(Object::Dictionary(dict))
}

impl MutableDocument {
    /// Set or clear one field's `/Lock` signature field lock dictionary
    /// (§12.7.3 Table 220, Table 233).
    ///
    /// `None` removes `/Lock`. `Some(lock)` replaces it with a dictionary
    /// carrying `/Type /Lock`, `/Action`, a non-empty `/Fields` array
    /// (required for `Include` and `Exclude`, omitted for `All` when empty)
    /// and `/P` when present. The action must be `All`, `Include` or
    /// `Exclude`, field names are bounded by the crate's text cap, and
    /// `/Fields` holds at most 4096 entries. Unknown fields and validation failures are
    /// refused before the document changes; unrelated field keys are
    /// preserved.
    pub fn set_form_field_lock(&mut self, name: &str, lock: Option<&FormFieldLock>) -> Result<()> {
        let field = crate::forms::field(self.base(), name)?
            .ok_or_else(|| Error::form(format!("no field named `{name}`")))?;
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let lock = match lock {
            Some(lock) => Some(lock_dictionary(lock)?),
            None => None,
        };
        let mut dict: Dictionary =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match lock {
            Some(lock) => {
                dict.insert("Lock", lock);
            }
            None => {
                dict.remove(b"Lock");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove one field's `/Lock` signature field lock dictionary.
    pub fn clear_form_field_lock(&mut self, name: &str) -> Result<()> {
        self.set_form_field_lock(name, None)
    }
}
