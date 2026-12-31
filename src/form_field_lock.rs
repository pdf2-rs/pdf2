//! AcroForm field `/Lock` signature field lock dictionaries
//! (§12.7.3 Table 220, Table 233).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::form_authoring::MAX_FORM_AUTHORING_ENTRIES;
use crate::forms::Field;
use crate::object::{Dictionary, Object};

/// The `/Action` names defined for a signature field lock dictionary
/// (Table 233).
pub const FIELD_LOCK_ACTIONS: [&str; 3] = ["All", "Include", "Exclude"];

/// A field's `/Lock` signature field lock dictionary (Table 220, Table 233).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFieldLock {
    /// `/Action`: which fields the signature locks: `All`, `Include` or
    /// `Exclude`.
    pub action: String,
    /// `/Fields`: the field names selected by `/Action`, in array order.
    pub fields: Vec<String>,
    /// `/P`: the access-permissions integer, when present.
    pub permissions: Option<i64>,
}

fn lock_type(document: &Document, dict: &Dictionary) -> Result<()> {
    let Some(value) = dict.get(b"Type") else {
        return Ok(());
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) if name == b"Lock" => Ok(()),
        Some(Object::Null) | None => Ok(()),
        _ => Err(Error::malformed("a field /Lock /Type must be /Lock")),
    }
}

fn lock_action(document: &Document, dict: &Dictionary) -> Result<String> {
    let Some(value) = dict.get(b"Action") else {
        return Err(Error::malformed("a field /Lock has no /Action"));
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) => {
            if name.iter().any(|byte| *byte < 0x20 || *byte == 0x7f) {
                return Err(Error::malformed(
                    "a field /Lock /Action must not contain control characters",
                ));
            }
            let action = crate::caps::bytes(&name)?;
            if !FIELD_LOCK_ACTIONS.contains(&action.as_str()) {
                return Err(Error::malformed(
                    "a field /Lock /Action must be All, Include or Exclude",
                ));
            }
            Ok(action)
        }
        _ => Err(Error::malformed("a field /Lock /Action must be a name")),
    }
}

fn lock_fields(document: &Document, dict: &Dictionary) -> Result<Vec<String>> {
    let Some(value) = dict.get(b"Fields") else {
        return Ok(Vec::new());
    };
    if let Object::Array(items) = value
        && items.len() > MAX_FORM_AUTHORING_ENTRIES
    {
        return Err(Error::TooMany {
            what: "a field /Lock /Fields array's entries",
            limit: MAX_FORM_AUTHORING_ENTRIES,
        });
    }
    let Some(resolved) = document.resolve_shallow(Some(value))? else {
        return Ok(Vec::new());
    };
    match resolved {
        Object::Null => Ok(Vec::new()),
        Object::Array(items) => {
            if items.len() > MAX_FORM_AUTHORING_ENTRIES {
                return Err(Error::TooMany {
                    what: "a field /Lock /Fields array's entries",
                    limit: MAX_FORM_AUTHORING_ENTRIES,
                });
            }
            let mut fields = Vec::with_capacity(items.len());
            for item in &items {
                match document.resolve_shallow(Some(item))? {
                    Some(Object::String(text)) => fields.push(crate::caps::text(&text)?),
                    _ => {
                        return Err(Error::malformed(
                            "a field /Lock /Fields entry is not a text string",
                        ));
                    }
                }
            }
            Ok(fields)
        }
        _ => Err(Error::malformed("a field /Lock /Fields must be an array")),
    }
}

fn lock_permissions(document: &Document, dict: &Dictionary) -> Result<Option<i64>> {
    let Some(value) = dict.get(b"P") else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Integer(permissions)) => Ok(Some(permissions)),
        Some(_) => Err(Error::malformed("a field /Lock /P is not an integer")),
    }
}

fn lock_from_dict(document: &Document, dict: &Dictionary) -> Result<FormFieldLock> {
    if dict.entries().len() > MAX_FORM_AUTHORING_ENTRIES {
        return Err(Error::TooMany {
            what: "a field /Lock dictionary's entries",
            limit: MAX_FORM_AUTHORING_ENTRIES,
        });
    }
    lock_type(document, dict)?;
    let action = lock_action(document, dict)?;
    let fields = lock_fields(document, dict)?;
    if action != "All" && fields.is_empty() {
        return Err(Error::malformed(
            "a field /Lock with /Action /Include or /Exclude requires a non-empty /Fields array",
        ));
    }
    Ok(FormFieldLock {
        action,
        fields,
        permissions: lock_permissions(document, dict)?,
    })
}

fn field_lock(document: &Document, field: &Field) -> Result<Option<FormFieldLock>> {
    // Table 220: /Lock sits on the field dictionary itself, not inherited
    // from ancestors or carried by widget kids.
    let Some(id) = field.write_id() else {
        return Ok(None);
    };
    let object = document.get_object(id)?;
    let Some(dict) = object.as_dict() else {
        return Ok(None);
    };
    let Some(value) = dict.get(b"Lock") else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Dictionary(lock)) => Ok(Some(lock_from_dict(document, &lock)?)),
        Some(_) => Err(Error::malformed("a field /Lock must be a dictionary")),
    }
}

impl Document {
    /// One field's `/Lock` signature field lock dictionary (Table 220,
    /// Table 233).
    ///
    /// Returns `None` when the field has no `/Lock`, or when `/Lock` is
    /// `null`. A document without a field named `name` yields
    /// [`Error::Form`]. The dictionary must be bounded to 4096 entries; an
    /// optional `/Type` must be `/Lock`; `/Action` is required and must be
    /// the name `All`, `Include` or `Exclude`; `/Fields` must be an array of
    /// at most 4096 text strings, non-empty when `/Action` is `Include` or
    /// `Exclude`; and `/P` must be an integer when present.
    /// Indirect dictionaries, names, strings, arrays and integers are
    /// resolved.
    pub fn form_field_lock(&self, name: &str) -> Result<Option<FormFieldLock>> {
        let field = crate::forms::field(self, name)?
            .ok_or_else(|| Error::form(format!("no field named `{name}`")))?;
        field_lock(self, &field)
    }

    /// Every AcroForm field's `/Lock` dictionary, in document order.
    ///
    /// A field without `/Lock` (or with an explicit `null`) contributes
    /// `None`. Each present dictionary is validated as in
    /// [`Document::form_field_lock`].
    pub fn form_field_locks(&self) -> Result<Vec<Option<FormFieldLock>>> {
        let fields = crate::forms::fields(self)?;
        let mut out = Vec::with_capacity(fields.len());
        for field in &fields {
            out.push(field_lock(self, field)?);
        }
        Ok(out)
    }
}
