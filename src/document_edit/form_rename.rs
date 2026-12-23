//! Renaming a form field's own `/T` entry (§12.7.3).
//!
//! The field tree is walked through the overlay so a field created in the same
//! session is renameable too. Only the field's own `/T` changes: descendants
//! inherit the new prefix because their fully-qualified names concatenate the
//! ancestor `/T` strings on every read.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

const MAX_FORM_DEPTH: usize = 64;
const MAX_FIELDS: usize = 65_536;

fn text_of(edit: &MutableDocument, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"T") else {
        return Ok(None);
    };
    match super::shallow(edit, Some(value))? {
        Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
        Some(Object::Name(name)) => Ok(Some(String::from_utf8_lossy(&name).into_owned())),
        _ => Ok(None),
    }
}

fn array_of(edit: &MutableDocument, value: &Object) -> Result<Vec<Object>> {
    match super::shallow(edit, Some(value))? {
        Some(Object::Array(items)) => Ok(items),
        Some(Object::Null) | None => Ok(Vec::new()),
        _ => Err(Error::malformed("a form field tree array is not an array")),
    }
}

fn walk(
    edit: &MutableDocument,
    items: &[Object],
    prefix: &str,
    depth: usize,
    visited: &mut usize,
    out: &mut Vec<(String, ObjectId)>,
) -> Result<()> {
    if depth > MAX_FORM_DEPTH {
        return Err(Error::malformed("the form field tree is nested too deeply"));
    }
    for item in items {
        let Some(id) = item.as_reference() else {
            continue;
        };
        let Some(dict) = edit.get_object(id)?.as_dict().cloned() else {
            continue;
        };
        if *visited >= MAX_FIELDS {
            return Err(Error::TooMany {
                what: "form field tree nodes",
                limit: MAX_FIELDS,
            });
        }
        *visited += 1;
        let own = text_of(edit, &dict)?;
        let qualified = match &own {
            Some(own) if prefix.is_empty() => own.clone(),
            Some(own) => format!("{prefix}.{own}"),
            None => String::from(prefix),
        };
        if own.is_some() {
            out.push((qualified.clone(), id));
        }
        if let Some(kids) = dict.get(b"Kids").cloned() {
            let kids = array_of(edit, &kids)?;
            walk(edit, &kids, &qualified, depth + 1, visited, out)?;
        }
    }
    Ok(())
}

fn acro_fields(edit: &MutableDocument) -> Result<Vec<(String, ObjectId)>> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    let Some(acro_value) = catalog.get(b"AcroForm") else {
        return Ok(Vec::new());
    };
    let Some(Object::Dictionary(acro)) = super::shallow(edit, Some(acro_value))? else {
        return Ok(Vec::new());
    };
    let Some(fields_value) = acro.get(b"Fields") else {
        return Ok(Vec::new());
    };
    let items = array_of(edit, fields_value)?;
    if items.len() > MAX_FIELDS {
        return Err(Error::TooMany {
            what: "form fields",
            limit: MAX_FIELDS,
        });
    }
    let mut out = Vec::new();
    let mut visited = 0;
    walk(edit, &items, "", 0, &mut visited, &mut out)?;
    Ok(out)
}

impl MutableDocument {
    /// Rename the form field `name` to the terminal name `new_name` and
    /// return the new fully-qualified name.
    ///
    /// `new_name` is the field's own `/T` segment: it must be non-empty, must
    /// not contain `.` and is capped by the text limit. A child of `Name`
    /// renamed `Middle` becomes `Name.Middle`; renaming `Name` to `Person`
    /// renames every descendant through the new prefix. Refuses an unknown
    /// field, a collision with an existing field or its descendant, an
    /// inline field without an object to write, and a malformed field tree,
    /// leaving the overlay unchanged.
    pub fn rename_form_field(&mut self, name: &str, new_name: &str) -> Result<String> {
        crate::caps::check_text(new_name)?;
        if new_name.is_empty() {
            return Err(Error::malformed("a field name must not be empty"));
        }
        if new_name.contains('.') {
            return Err(Error::malformed("a field's own name must not contain `.`"));
        }
        let fields = acro_fields(self)?;
        let Some((old, id)) = fields
            .iter()
            .find(|(qualified, _)| qualified == name)
            .cloned()
        else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let prefix = old.rsplit_once('.').map(|(parent, _)| parent);
        let new_qualified = match prefix {
            Some(parent) => format!("{parent}.{new_name}"),
            None => String::from(new_name),
        };
        let descendant_prefix = format!("{new_qualified}.");
        for (other, other_id) in &fields {
            if *other_id == id {
                continue;
            }
            if other == &new_qualified || other.starts_with(&descendant_prefix) {
                return Err(Error::form(format!(
                    "a field named `{new_qualified}` already exists"
                )));
            }
        }
        if new_qualified == old {
            return Ok(new_qualified);
        }
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::form("the field object is not a dictionary"))?;
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(new_name);
        dict.insert("T", Object::String(string));
        self.set_object(id, Object::Dictionary(dict));
        Ok(new_qualified)
    }
}
