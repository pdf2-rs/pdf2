//! Early-exit check for whether a document has an AcroForm field.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::forms::{Inherited, MAX_FORM_DEPTH, acro_form, widget_of, widget_of_dict};
use crate::forms_lookup::{charge_widgets, inherit_values, widget_kids};
use crate::object::{Dictionary, Object, ObjectId};

impl Document {
    /// Whether the document's `/AcroForm` has at least one field.
    ///
    /// Returns `true` as soon as the first field is found, without
    /// materializing every [`crate::Field`]. A document without an
    /// `/AcroForm`, or with an absent, null or empty `/Fields`, answers
    /// `false`. Malformed `/AcroForm` structures encountered before a field
    /// is found are refused with the same errors and caps as
    /// [`crate::fields`].
    pub fn has_form_fields(&self) -> Result<bool> {
        let Some(acro) = acro_form(self)? else {
            return Ok(false);
        };
        let Some(fields_value) = acro.get(b"Fields") else {
            return Ok(false);
        };
        let owned;
        let items: &[Object] = match fields_value {
            Object::Array(items) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "/AcroForm /Fields entries",
                        limit: 4096,
                    });
                }
                items.as_slice()
            }
            Object::Reference(id) => match self.get_object(*id)? {
                Object::Array(items) => {
                    if items.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "/AcroForm /Fields entries",
                            limit: 4096,
                        });
                    }
                    owned = items;
                    owned.as_slice()
                }
                Object::Null => return Ok(false),
                _ => return Err(Error::malformed("/AcroForm /Fields is not an array")),
            },
            Object::Null => return Ok(false),
            _ => return Err(Error::malformed("/AcroForm /Fields is not an array")),
        };
        let mut widgets_used = 0usize;
        for field in items {
            let field_dict = match self.resolve_shallow(Some(field))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(_) => {
                    return Err(Error::malformed(
                        "an /AcroForm /Fields entry is not a dictionary",
                    ));
                }
                None => return Err(Error::malformed("an /AcroForm /Fields entry is null")),
            };
            let mut field_ids = Vec::new();
            if let Some(id) = field.as_reference() {
                field_ids.push(id);
            }
            if has_field(
                self,
                &field_dict,
                String::new(),
                &Inherited::default(),
                &field_ids,
                0,
                &mut widgets_used,
            )? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Walk one field-tree node far enough to prove a field exists, validating
/// the same shape [`crate::forms::fields`] does on the way to its first leaf.
#[allow(clippy::too_many_arguments)]
fn has_field(
    document: &Document,
    dict: &Dictionary,
    prefix: String,
    inherited: &Inherited,
    ids: &[ObjectId],
    depth: usize,
    widgets_used: &mut usize,
) -> Result<bool> {
    if depth >= MAX_FORM_DEPTH {
        return Err(Error::TooMany {
            what: "form field depth",
            limit: MAX_FORM_DEPTH,
        });
    }
    let name_part = match document.resolve_shallow(dict.get(b"T"))? {
        Some(Object::String(string)) => crate::caps::text(&string)?,
        Some(Object::Name(name)) => crate::caps::bytes(&name)?,
        _ => String::new(),
    };
    let mut name = prefix;
    if !name.is_empty() && !name_part.is_empty() {
        name.push('.');
    }
    name.push_str(&name_part);
    crate::caps::check_text(&name)?;

    let mut inherited = inherited.clone();
    if let Some(kind) = document
        .resolve_shallow(dict.get(b"FT"))?
        .and_then(|value| value.as_name().and_then(crate::forms::FieldKind::from_name))
    {
        inherited.kind = Some(kind);
    }
    if let Some(flags) = document
        .resolve_shallow(dict.get(b"Ff"))?
        .and_then(|value| value.as_integer())
    {
        inherited.flags = Some(flags);
    }
    inherit_values(document, dict, &mut inherited)?;
    if let Some(Object::String(da)) = document.resolve_shallow(dict.get(b"DA"))? {
        inherited.default_appearance = Some(crate::caps::text(&da)?);
    }
    if let Some(quadding) = document
        .resolve_shallow(dict.get(b"Q"))?
        .and_then(|value| value.as_integer())
    {
        inherited.quadding = Some(quadding);
    }

    let owned_kids;
    let kids: Option<&[Object]> = match dict.get(b"Kids") {
        Some(Object::Array(items)) => Some(items.as_slice()),
        Some(value @ Object::Reference(_)) => {
            owned_kids = match document.resolve(Some(value))? {
                Some(Object::Array(items)) => Some(items),
                _ => None,
            };
            owned_kids.as_deref()
        }
        _ => None,
    };
    let mut kids_widgets = None;
    if let Some(items) = kids {
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/Kids entries",
                limit: 4096,
            });
        }
        if !items.is_empty() {
            if let Some(widgets) = widget_kids(document, items)? {
                kids_widgets = Some(widgets);
            } else {
                for kid in items {
                    let kid_dict = match document.resolve_shallow(Some(kid))? {
                        Some(Object::Dictionary(dict)) => dict,
                        Some(_) => {
                            return Err(Error::malformed("a /Kids entry is not a dictionary"));
                        }
                        None => return Err(Error::malformed("a /Kids entry is null")),
                    };
                    let mut kid_ids = Vec::with_capacity(ids.len() + 1);
                    if let Some(id) = kid.as_reference() {
                        kid_ids.push(id);
                    }
                    kid_ids.extend_from_slice(ids);
                    if has_field(
                        document,
                        &kid_dict,
                        name.clone(),
                        &inherited,
                        &kid_ids,
                        depth + 1,
                        widgets_used,
                    )? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
        }
    }

    let mut widgets = kids_widgets.unwrap_or_default();
    if let Some(widget) = widget_of_dict(document, dict, ids.first().copied())? {
        widgets.push(widget);
    }
    if let Some(reference) = dict.get(b"Widget")
        && let Some(widget) = widget_of(document, reference, reference.as_reference())?
    {
        widgets.push(widget);
    }
    charge_widgets(widgets_used, widgets.len())?;
    if inherited.kind.is_none() {
        return Err(Error::malformed(
            "a field dictionary carries no /FT and no ancestor has one",
        ));
    }
    Ok(true)
}
