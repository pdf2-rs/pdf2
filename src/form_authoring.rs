//! Form authoring read model: field `/AA` additional actions, the `/AcroForm`
//! `/CO` calculation order, `/NeedAppearances` and `/SigFlags` settings and
//! widget `/MK` appearance characteristics (§12.7.2, §12.7.3, §12.5.2).
//!
//! The corresponding write methods live on [`crate::MutableDocument`]:
//! `set_field_additional_actions`, `set_form_calculation_order`,
//! `set_form_need_appearances`, `set_form_signature_flags` and
//! `set_field_widget_appearance`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::action::Action;
use crate::additional_actions::trigger;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::forms::Field;
use crate::object::{Dictionary, Object, ObjectId};

/// Most entries the form authoring readers accept in one dictionary or array.
pub const MAX_FORM_AUTHORING_ENTRIES: usize = 4096;

/// A field's `/AA` additional-actions dictionary (§12.7.3, Table 222).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldAdditionalActions {
    /// `/K`: when the user changes a field's value.
    pub keystroke: Option<Action>,
    /// `/F`: before the field's value is displayed.
    pub format: Option<Action>,
    /// `/V`: when the field's value changes.
    pub validate: Option<Action>,
    /// `/C`: when another field's value changes and this field is in `/CO`.
    pub calculate: Option<Action>,
}

/// One widget's `/MK` appearance characteristics (§12.5.2, Table 189).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetAppearance {
    /// `/BG`: the background colour as RGB components in `0..=1`.
    pub background: Option<[f64; 3]>,
    /// `/BC`: the border colour as RGB components in `0..=1`.
    pub border: Option<[f64; 3]>,
    /// `/R`: the clockwise rotation in degrees: 0, 90, 180 or 270.
    pub rotation: i64,
    /// `/CA`: the normal caption string.
    pub caption: Option<String>,
}

/// Every widget's appearance characteristics for one form field.
#[derive(Debug, Clone, PartialEq)]
pub struct FormFieldAppearances {
    /// The fully-qualified field name.
    pub name: String,
    /// One entry per widget annotation, in document order.
    pub widgets: Vec<WidgetAppearance>,
}

fn field_write_id(field: &Field) -> Option<ObjectId> {
    field
        .write_id()
        .or_else(|| field.widgets.iter().find_map(|widget| widget.id))
}

fn color_from_array(document: &Document, value: &Object) -> Result<Option<[f64; 3]>> {
    if let Object::Array(items) = value
        && items.len() > 4
    {
        return Err(Error::malformed(
            "a widget /MK colour array has more than four components",
        ));
    }
    let Some(Object::Array(items)) = document.resolve_shallow(Some(value))? else {
        return Ok(None);
    };
    if items.len() > 4 {
        return Err(Error::malformed(
            "a widget /MK colour array has more than four components",
        ));
    }
    let mut components = Vec::with_capacity(items.len());
    for item in items {
        match document.resolve_shallow(Some(&item))? {
            Some(Object::Real(value)) if value.is_finite() => {
                components.push(value.clamp(0.0, 1.0));
            }
            Some(Object::Integer(value)) => components.push((value as f64).clamp(0.0, 1.0)),
            Some(Object::Null) | None => return Ok(None),
            _ => return Ok(None),
        }
    }
    Ok(match components.as_slice() {
        [gray] => Some([*gray, *gray, *gray]),
        [red, green, blue] => Some([*red, *green, *blue]),
        [cyan, magenta, yellow, black] => Some([
            (1.0 - cyan) * (1.0 - black),
            (1.0 - magenta) * (1.0 - black),
            (1.0 - yellow) * (1.0 - black),
        ]),
        _ => None,
    })
}

fn appearance_color(document: &Document, mk: &Dictionary, key: &[u8]) -> Result<Option<[f64; 3]>> {
    match mk.get(key) {
        Some(value) => color_from_array(document, value),
        None => Ok(None),
    }
}

fn appearance_rotation(document: &Document, mk: &Dictionary) -> Result<i64> {
    match mk.get(b"R") {
        Some(value) => match document.resolve_shallow(Some(value))? {
            Some(Object::Integer(value)) if matches!(value, 0 | 90 | 180 | 270) => Ok(value),
            Some(Object::Real(value))
                if value.is_finite()
                    && matches!(value as i64, 0 | 90 | 180 | 270)
                    && value as i64 as f64 == value =>
            {
                Ok(value as i64)
            }
            Some(Object::Null) | None => Ok(0),
            Some(_) => Ok(0),
        },
        None => Ok(0),
    }
}

fn appearance_caption(document: &Document, mk: &Dictionary) -> Result<Option<String>> {
    match mk.get(b"CA") {
        Some(value) => match document.resolve_shallow(Some(value))? {
            Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
            Some(Object::Null) | None => Ok(None),
            Some(_) => Err(Error::malformed(
                "a widget /MK /CA caption must be a string",
            )),
        },
        None => Ok(None),
    }
}

impl Document {
    /// Read the `/AcroForm /DA` default appearance string, `None` when absent.
    pub fn form_default_appearance(&self) -> Result<Option<String>> {
        let Some(acro) = crate::forms::acro_form(self)? else {
            return Ok(None);
        };
        let Some(value) = acro.get(b"DA") else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("/AcroForm /DA must be a string")),
        }
    }

    /// Read the `/AcroForm /Q` default quadding, `None` when absent.
    pub fn form_default_quadding(&self) -> Result<Option<i64>> {
        let Some(acro) = crate::forms::acro_form(self)? else {
            return Ok(None);
        };
        let Some(value) = acro.get(b"Q") else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Integer(value)) if (0..=2).contains(&value) => Ok(Some(value)),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("/AcroForm /Q must be 0, 1 or 2")),
        }
    }

    /// Read `/AcroForm /NeedAppearances` (§12.7.2).
    ///
    /// Returns `false` when the document has no `/AcroForm` or no
    /// `/NeedAppearances` entry, and treats `null` as absent. A present value
    /// that is not a boolean is refused as malformed.
    pub fn form_need_appearances(&self) -> Result<bool> {
        let Some(acro) = crate::forms::acro_form(self)? else {
            return Ok(false);
        };
        let Some(value) = acro.get(b"NeedAppearances") else {
            return Ok(false);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Boolean(value)) => Ok(value),
            Some(Object::Null) | None => Ok(false),
            Some(_) => Err(Error::malformed(
                "/AcroForm /NeedAppearances must be a boolean",
            )),
        }
    }

    /// Read `/AcroForm /SigFlags` (§12.7.2).
    ///
    /// Returns `0` when the document has no `/AcroForm` or no `/SigFlags`
    /// entry, and treats `null` as absent. The value is validated to
    /// `0..=3` like [`crate::MutableDocument::set_form_signature_flags`]:
    /// bit 1 records existing signatures and bit 2 append-only mode. A
    /// non-integer or out-of-range value is refused as malformed.
    pub fn form_signature_flags(&self) -> Result<i64> {
        let Some(acro) = crate::forms::acro_form(self)? else {
            return Ok(0);
        };
        let Some(value) = acro.get(b"SigFlags") else {
            return Ok(0);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Integer(value)) if (0..=3).contains(&value) => Ok(value),
            Some(Object::Null) | None => Ok(0),
            _ => Err(Error::malformed("/AcroForm /SigFlags must be 0, 1, 2 or 3")),
        }
    }

    /// Read the `/AA` additional-actions dictionary of the field `name`.
    ///
    /// Returns `None` when the field has no `/AA`; a missing field is
    /// [`Error::Form`], and a malformed dictionary or oversized entry is
    /// refused. Trigger actions are read through the same model as the
    /// catalog and page `/AA` readers.
    pub fn field_additional_actions(&self, name: &str) -> Result<Option<FieldAdditionalActions>> {
        let field = crate::forms::field(self, name)?
            .ok_or_else(|| Error::form(alloc::format!("no field named `{name}`")))?;
        let Some(id) = field_write_id(&field) else {
            return Ok(None);
        };
        let object = self.get_object(id)?;
        let dict = object
            .as_dict()
            .ok_or_else(|| Error::malformed("the field's object is not a dictionary"))?;
        let Some(value) = dict.get(b"AA") else {
            return Ok(None);
        };
        let aa = match self.resolve_shallow(Some(value))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => return Ok(None),
            _ => return Err(Error::malformed("/AA must be a dictionary")),
        };
        if aa.entries().len() > MAX_FORM_AUTHORING_ENTRIES {
            return Err(Error::TooMany {
                what: "a field /AA dictionary's entries",
                limit: MAX_FORM_AUTHORING_ENTRIES,
            });
        }
        Ok(Some(FieldAdditionalActions {
            keystroke: trigger(self, &aa, b"K")?,
            format: trigger(self, &aa, b"F")?,
            validate: trigger(self, &aa, b"V")?,
            calculate: trigger(self, &aa, b"C")?,
        }))
    }

    /// Read the `/AcroForm /CO` field calculation order (§12.7.2).
    ///
    /// Returns field names in the order `/CO` lists them. A document without
    /// an `/AcroForm` or `/CO` returns an empty list; entries that are not
    /// field references, reference an unknown object, repeat a field or exceed
    /// 4096 entries are refused.
    pub fn form_calculation_order(&self) -> Result<Vec<String>> {
        let Some(mut acro) = crate::forms::acro_form(self)? else {
            return Ok(Vec::new());
        };
        let Some(value) = acro.remove(b"CO") else {
            return Ok(Vec::new());
        };
        let items = match value {
            Object::Array(items) => {
                if items.len() > MAX_FORM_AUTHORING_ENTRIES {
                    return Err(Error::TooMany {
                        what: "the /AcroForm /CO array",
                        limit: MAX_FORM_AUTHORING_ENTRIES,
                    });
                }
                items
            }
            Object::Null => return Ok(Vec::new()),
            Object::Reference(id) => {
                let resolved = self.with_object(id, |object| match object {
                    Object::Array(items) => {
                        if items.len() > MAX_FORM_AUTHORING_ENTRIES {
                            return Err(Error::TooMany {
                                what: "the /AcroForm /CO array",
                                limit: MAX_FORM_AUTHORING_ENTRIES,
                            });
                        }
                        Ok(Some(items.clone()))
                    }
                    Object::Null => Ok(None),
                    _ => Err(Error::malformed("/AcroForm /CO must be an array")),
                })?;
                match resolved {
                    Some(items) => items,
                    None => return Ok(Vec::new()),
                }
            }
            _ => return Err(Error::malformed("/AcroForm /CO must be an array")),
        };
        let fields = crate::forms::fields(self)?;
        let mut by_id: BTreeMap<u32, &str> = BTreeMap::new();
        for field in &fields {
            for id in &field.ids {
                by_id.entry(id.number).or_insert(field.name.as_str());
            }
        }
        let mut seen: BTreeMap<&str, ()> = BTreeMap::new();
        let mut order = Vec::with_capacity(items.len());
        for item in &items {
            let id = item.as_reference().ok_or_else(|| {
                Error::malformed("/AcroForm /CO entries must be field references")
            })?;
            let name = *by_id.get(&id.number).ok_or_else(|| {
                Error::malformed("/AcroForm /CO names an object that is not a form field")
            })?;
            if seen.insert(name, ()).is_some() {
                return Err(Error::malformed(
                    "/AcroForm /CO names a field more than once",
                ));
            }
            order.push(String::from(name));
        }
        Ok(order)
    }

    /// Read every form field's widget appearance characteristics (§12.5.2).
    ///
    /// Each widget contributes its `/MK` background and border colours,
    /// rotation (defaulting to 0) and caption. A field without widgets returns
    /// an entry with an empty widget list.
    pub fn form_field_appearances(&self) -> Result<Vec<FormFieldAppearances>> {
        let fields = crate::forms::fields(self)?;
        let mut out = Vec::with_capacity(fields.len());
        for field in &fields {
            let mut widgets = Vec::with_capacity(field.widgets.len());
            for widget in &field.widgets {
                let Some(value) = widget.dict.get(b"MK") else {
                    widgets.push(WidgetAppearance::default());
                    continue;
                };
                let mk = match self.resolve_shallow(Some(value))? {
                    Some(Object::Dictionary(dict)) => dict,
                    Some(Object::Null) | None => {
                        widgets.push(WidgetAppearance::default());
                        continue;
                    }
                    _ => return Err(Error::malformed("a widget /MK must be a dictionary")),
                };
                if mk.entries().len() > MAX_FORM_AUTHORING_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a widget /MK dictionary's entries",
                        limit: MAX_FORM_AUTHORING_ENTRIES,
                    });
                }
                widgets.push(WidgetAppearance {
                    background: appearance_color(self, &mk, b"BG")?,
                    border: appearance_color(self, &mk, b"BC")?,
                    rotation: appearance_rotation(self, &mk)?,
                    caption: appearance_caption(self, &mk)?,
                });
            }
            out.push(FormFieldAppearances {
                name: field.name.clone(),
                widgets,
            });
        }
        Ok(out)
    }
}
