//! Direct lookup of one named form field without materializing the whole tree.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::forms::{
    Field, Inherited, MAX_FORM_DEPTH, MAX_FORM_FIELDS, acro_form, field_value, widget_of,
    widget_of_dict,
};
use crate::object::{Dictionary, Object, ObjectId};

/// Most widgets every field in one `/AcroForm` may carry together. A shared
/// field subtree or a shared `/Kids` array can otherwise clone the same widget
/// dictionary once per leaf and multiply memory past the object budget.
pub(crate) const MAX_FORM_WIDGETS: usize = 65_536;

/// Charge `count` widgets against the aggregate form widget ceiling.
pub(crate) fn charge_widgets(used: &mut usize, count: usize) -> Result<()> {
    *used = used
        .checked_add(count)
        .filter(|total| *total <= MAX_FORM_WIDGETS)
        .ok_or(Error::TooMany {
            what: "form widgets",
            limit: MAX_FORM_WIDGETS,
        })?;
    Ok(())
}

/// Refuse a direct array past `limit` before [`Document::resolve`] descends
/// into it: resolving clones every referenced object, so an oversized crafted
/// array would otherwise pay for all its entries before the caller's ceiling.
pub(crate) fn check_array_entries(value: &Object, limit: usize, what: &'static str) -> Result<()> {
    if let Object::Array(items) = value
        && items.len() > limit
    {
        return Err(Error::TooMany { what, limit });
    }
    Ok(())
}

/// Apply a field's own `/V` and `/DV`. A null entry is equivalent to an
/// absent one (7.3.9), so it leaves the nearest ancestor's value inherited.
pub(crate) fn inherit_values(
    document: &Document,
    dict: &Dictionary,
    inherited: &mut Inherited,
) -> Result<()> {
    for (key, slot) in [
        (&b"V"[..], &mut inherited.value),
        (&b"DV"[..], &mut inherited.default),
    ] {
        if let Some(value) = dict
            .get(key)
            .map_or(Ok(None), |value| field_value(document, value))?
        {
            *slot = Some(value);
        }
    }
    Ok(())
}

pub(crate) fn field(document: &Document, target: &str) -> Result<Option<Field>> {
    let Some(acro) = acro_form(document)? else {
        return Ok(None);
    };
    let Some(fields_value) = acro.get(b"Fields") else {
        return Ok(None);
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
        Object::Reference(id) => match document.get_object(*id)? {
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
            Object::Null => return Ok(None),
            _ => return Err(Error::malformed("/AcroForm /Fields is not an array")),
        },
        Object::Null => return Ok(None),
        _ => return Err(Error::malformed("/AcroForm /Fields is not an array")),
    };
    let mut nodes = 0usize;
    for field in items {
        let field_dict = match document.resolve_shallow(Some(field))? {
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
        if let Some(found) = find_field(
            document,
            &field_dict,
            String::new(),
            &Inherited::default(),
            &field_ids,
            0,
            target,
            &mut nodes,
        )? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
fn find_field(
    document: &Document,
    dict: &Dictionary,
    prefix: String,
    inherited: &Inherited,
    ids: &[ObjectId],
    depth: usize,
    target: &str,
    nodes: &mut usize,
) -> Result<Option<Field>> {
    if depth >= MAX_FORM_DEPTH {
        return Err(Error::TooMany {
            what: "form field depth",
            limit: MAX_FORM_DEPTH,
        });
    }
    if *nodes >= MAX_FORM_FIELDS {
        return Err(Error::TooMany {
            what: "form fields",
            limit: MAX_FORM_FIELDS,
        });
    }
    *nodes += 1;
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
                    if let Some(found) = find_field(
                        document,
                        &kid_dict,
                        name.clone(),
                        &inherited,
                        &kid_ids,
                        depth + 1,
                        target,
                        nodes,
                    )? {
                        return Ok(Some(found));
                    }
                }
                return Ok(None);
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
    let kind = inherited.kind.ok_or_else(|| {
        Error::malformed("a field dictionary carries no /FT and no ancestor has one")
    })?;
    if name != target {
        return Ok(None);
    }
    Ok(Some(Field {
        name,
        kind,
        value: inherited.value,
        default: inherited.default,
        flags: inherited.flags.unwrap_or(0),
        default_appearance: inherited.default_appearance,
        quadding: inherited.quadding.unwrap_or(0),
        ids: ids.to_vec(),
        widgets,
    }))
}

/// The widget annotations of a terminal field whose `/Kids` array holds only
/// widget dictionaries (no `/T`, no nested `/Kids`). `None` keeps the normal
/// field-tree recursion for a `/Kids` array of child fields.
pub(crate) fn widget_kids(
    document: &Document,
    items: &[Object],
) -> Result<Option<Vec<crate::forms::Widget>>> {
    let mut widgets = Vec::with_capacity(items.len());
    for kid in items {
        let Some(Object::Dictionary(dict)) = document.resolve_shallow(Some(kid))? else {
            return Ok(None);
        };
        let is_widget = matches!(
            document.resolve_shallow(dict.get(b"Subtype"))?,
            Some(Object::Name(name)) if name.as_slice() == b"Widget"
        );
        if !is_widget || dict.get(b"T").is_some() || dict.get(b"Kids").is_some() {
            return Ok(None);
        }
        let Some(widget) = widget_of(document, kid, kid.as_reference())? else {
            return Ok(None);
        };
        widgets.push(widget);
    }
    Ok(Some(widgets))
}

impl Field {
    /// Appearance state names carried by a button field's widgets under
    /// `/AP /N`.
    ///
    /// A checkbox or radio widget uses a state dictionary keyed by `Off` and
    /// each on-state; a push button has a single normal appearance stream and
    /// therefore no states. Names are returned in first-seen order.
    pub fn button_states(&self, document: &Document) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for widget in &self.widgets {
            let Some(ap) = widget.dict.get(b"AP") else {
                continue;
            };
            let Some(Object::Dictionary(ap)) = document.resolve_shallow(Some(ap))? else {
                continue;
            };
            let Some(normal) = ap.get(b"N") else {
                continue;
            };
            let Some(Object::Dictionary(states)) = document.resolve_shallow(Some(normal))? else {
                continue;
            };
            if states.entries().len() > 4096 {
                return Err(Error::TooMany {
                    what: "an /AP /N state dictionary's entries",
                    limit: 4096,
                });
            }
            for (key, _) in states.entries() {
                let Ok(name) = core::str::from_utf8(key) else {
                    continue;
                };
                if !name.is_empty() && !out.iter().any(|seen: &String| seen == name) {
                    out.push(String::from(name));
                }
            }
        }
        Ok(out)
    }

    /// All selected values of a choice field from its `/V` entry, in array
    /// order. A single string returns one value; an absent, null or empty
    /// value returns an empty list; malformed arrays are refused. An inherited
    /// `/V` comes from the nearest ancestor field that carries one.
    pub fn choice_values(&self, document: &Document) -> Result<Vec<String>> {
        let mut value = None;
        for id in &self.ids {
            let object = document.get_object(*id)?;
            let Some(dict) = object.as_dict() else {
                continue;
            };
            let Some(entry) = dict.get(b"V") else {
                continue;
            };
            check_array_entries(entry, 4096, "a choice field /V array's entries")?;
            match document.resolve_shallow(Some(entry))? {
                // A null entry is equivalent to an absent one (7.3.9): keep
                // looking for the nearest ancestor's value.
                Some(Object::Null) | None => continue,
                Some(_) => {
                    value = Some(entry.clone());
                    break;
                }
            }
        }
        let Some(value) = value else {
            return Ok(Vec::new());
        };
        check_array_entries(&value, 4096, "a choice field /V array's entries")?;
        match document.resolve_shallow(Some(&value))? {
            Some(Object::String(string)) => Ok(alloc::vec![crate::caps::text(&string)?]),
            Some(Object::Array(items)) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "a choice field /V array's entries",
                        limit: 4096,
                    });
                }
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    match document.resolve_shallow(Some(&item))? {
                        Some(Object::String(string)) => {
                            values.push(crate::caps::text(&string)?);
                        }
                        Some(Object::Null) | None => {}
                        Some(_) => {
                            return Err(Error::malformed(
                                "a field /V array holds something that is not a string",
                            ));
                        }
                    }
                }
                Ok(values)
            }
            Some(Object::Null) | None => Ok(Vec::new()),
            Some(_) => Err(Error::malformed(
                "a field /V is neither a string nor an array",
            )),
        }
    }
}
