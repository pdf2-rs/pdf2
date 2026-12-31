//! Page and annotation rectilinear measure array authoring (§12.9.1 Tables
//! 267-268).

use alloc::vec;
use alloc::vec::Vec;

use super::authoring_text::{name_object, text_object};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::measure_rectilinear::{NumberFormat, RectilinearMeasure};
use crate::object::{Dictionary, Object};

/// Ceiling on number-format array elements, matching the reader's limits.
const MAX_ENTRIES: usize = 4096;

/// The modeled rectilinear entries and their dictionary keys, in the order
/// used by the array setter.
const KEYS: [(&str, &[u8]); 8] = [
    ("X", b"X"),
    ("Y", b"Y"),
    ("D", b"D"),
    ("A", b"A"),
    ("T", b"T"),
    ("S", b"S"),
    ("O", b"O"),
    ("CYX", b"CYX"),
];

fn number_format_object(format: &NumberFormat) -> Result<Object> {
    if !format.conversion.is_finite() {
        return Err(Error::malformed(
            "a number format /C conversion factor must be finite",
        ));
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("NumberFormat"));
    dict.insert("U", text_object(&format.unit)?);
    dict.insert("C", Object::Real(format.conversion));
    if let Some(fraction) = &format.fraction {
        if !matches!(fraction.as_str(), "D" | "F" | "R" | "T") {
            return Err(Error::malformed("a number format /F must be D, F, R or T"));
        }
        dict.insert(
            "F",
            name_object(fraction, "a number format /F must not be empty")?,
        );
    }
    if let Some(precision) = format.precision {
        if precision <= 0 {
            return Err(Error::malformed(
                "a number format /D must be a positive integer",
            ));
        }
        dict.insert("D", Object::Integer(precision));
    }
    if let Some(fixed) = format.fixed {
        dict.insert("FD", Object::Boolean(fixed));
    }
    if let Some(text) = &format.thousands_separator {
        dict.insert("RT", text_object(text)?);
    }
    if let Some(text) = &format.decimal_separator {
        dict.insert("RD", text_object(text)?);
    }
    if let Some(text) = &format.prefix {
        dict.insert("PS", text_object(text)?);
    }
    if let Some(text) = &format.suffix {
        dict.insert("SS", text_object(text)?);
    }
    if let Some(position) = &format.label_position {
        if !matches!(position.as_str(), "S" | "P") {
            return Err(Error::malformed("a number format /O must be S or P"));
        }
        dict.insert(
            "O",
            name_object(position, "a number format /O must not be empty")?,
        );
    }
    Ok(Object::Dictionary(dict))
}

fn number_formats_object(formats: &[NumberFormat]) -> Result<Object> {
    if formats.len() > MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "a rectilinear number format array's entries",
            limit: MAX_ENTRIES,
        });
    }
    let mut items = Vec::with_capacity(formats.len());
    for format in formats {
        items.push(number_format_object(format)?);
    }
    Ok(Object::Array(items))
}

/// Validate a rectilinear value and build the eight modeled objects, with
/// `None` for an entry that is absent and must be removed.
fn modeled_entries(measure: &RectilinearMeasure) -> Result<[Option<Object>; 8]> {
    let array = |formats: &[NumberFormat]| -> Result<Option<Object>> {
        if formats.is_empty() {
            Ok(None)
        } else {
            Ok(Some(number_formats_object(formats)?))
        }
    };
    let origin = match measure.origin {
        Some([x, y]) => {
            if !x.is_finite() || !y.is_finite() {
                return Err(Error::malformed(
                    "a rectilinear /O origin must contain finite numbers",
                ));
            }
            Some(Object::Array(vec![Object::Real(x), Object::Real(y)]))
        }
        None => None,
    };
    let cyx = match measure.cyx {
        Some(factor) if factor.is_finite() => Some(Object::Real(factor)),
        Some(_) => {
            return Err(Error::malformed("a rectilinear /CYX factor must be finite"));
        }
        None => None,
    };
    Ok([
        array(&measure.x)?,
        array(&measure.y)?,
        array(&measure.distance)?,
        array(&measure.area)?,
        array(&measure.angle)?,
        array(&measure.slope)?,
        origin,
        cyx,
    ])
}

fn apply_entries(dict: &mut Dictionary, values: &[Option<Object>; 8]) -> bool {
    let mut changed = false;
    for ((name, key), value) in KEYS.iter().zip(values) {
        match value {
            Some(object) => {
                dict.insert(*name, object.clone());
                changed = true;
            }
            None => {
                if dict.remove(key).is_some() {
                    changed = true;
                }
            }
        }
    }
    changed
}

/// A measure dictionary with no modeled or unrelated content, only the
/// optional `/Type` and `/Subtype` header the setter or a producer wrote.
fn is_empty_measure(dict: &Dictionary) -> bool {
    dict.entries()
        .iter()
        .all(|(key, _)| key.as_slice() == b"Type" || key.as_slice() == b"Subtype")
}

fn new_measure_dictionary(values: &[Option<Object>; 8]) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Measure"));
    dict.insert("Subtype", Object::name("RL"));
    apply_entries(&mut dict, values);
    dict
}

fn annotation_target(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<Dictionary> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items
        .get(annotation_index)
        .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
    let Some(Object::Dictionary(dictionary)) = edit.resolve_shallow(Some(entry))? else {
        return Err(Error::malformed("annotation is not a dictionary"));
    };
    if let Some(kind) = dictionary.get(b"Type")
        && let Some(Object::Name(name)) = edit.resolve_shallow(Some(kind))?
        && name != b"Annot"
    {
        return Err(Error::malformed("the target is not an annotation"));
    }
    let subtype = match dictionary.get(b"Subtype") {
        Some(value) => edit.resolve_shallow(Some(value))?,
        None => None,
    };
    if !matches!(subtype, Some(Object::Name(_))) {
        return Err(Error::malformed("the target is not an annotation"));
    }
    Ok(dictionary)
}

fn update_page_measure(
    edit: &mut MutableDocument,
    index: usize,
    values: &[Option<Object>; 8],
) -> Result<()> {
    let (page_id, mut page) = edit.editable_page(index)?;
    match page.get(b"Measure").cloned() {
        None | Some(Object::Null) => {
            if values.iter().all(Option::is_none) {
                return Ok(());
            }
            page.insert(
                "Measure",
                Object::Dictionary(new_measure_dictionary(values)),
            );
            edit.set_object(page_id, Object::Dictionary(page));
        }
        Some(Object::Reference(id)) => {
            let existing = edit.get_object(id)?;
            if let Some(mut dict) = existing.as_dict().cloned() {
                apply_entries(&mut dict, values);
                if is_empty_measure(&dict) {
                    page.remove(b"Measure");
                    edit.set_object(page_id, Object::Dictionary(page));
                } else {
                    edit.set_object(id, Object::Dictionary(dict));
                }
            } else {
                if values.iter().all(Option::is_none) {
                    return Ok(());
                }
                page.insert(
                    "Measure",
                    Object::Dictionary(new_measure_dictionary(values)),
                );
                edit.set_object(page_id, Object::Dictionary(page));
            }
        }
        Some(Object::Dictionary(mut dict)) => {
            apply_entries(&mut dict, values);
            if is_empty_measure(&dict) {
                page.remove(b"Measure");
            } else {
                page.insert("Measure", Object::Dictionary(dict));
            }
            edit.set_object(page_id, Object::Dictionary(page));
        }
        Some(_) => {
            if values.iter().all(Option::is_none) {
                return Ok(());
            }
            page.insert(
                "Measure",
                Object::Dictionary(new_measure_dictionary(values)),
            );
            edit.set_object(page_id, Object::Dictionary(page));
        }
    }
    Ok(())
}

fn update_annotation_measure(
    edit: &mut MutableDocument,
    index: usize,
    annotation_index: usize,
    values: &[Option<Object>; 8],
) -> Result<()> {
    let dictionary = annotation_target(edit, index, annotation_index)?;
    match dictionary.get(b"Measure").cloned() {
        None | Some(Object::Null) => {
            if values.iter().all(Option::is_none) {
                return Ok(());
            }
            let measure = Object::Dictionary(new_measure_dictionary(values));
            edit.update_annotation(index, annotation_index, move |dict| {
                dict.insert("Measure", measure);
            })
        }
        Some(Object::Reference(id)) => {
            let existing = edit.get_object(id)?;
            if let Some(mut dict) = existing.as_dict().cloned() {
                let changed = apply_entries(&mut dict, values);
                if is_empty_measure(&dict) {
                    edit.update_annotation(index, annotation_index, |dict| {
                        dict.remove(b"Measure");
                    })
                } else if changed {
                    edit.set_object(id, Object::Dictionary(dict));
                    Ok(())
                } else {
                    Ok(())
                }
            } else {
                if values.iter().all(Option::is_none) {
                    return Ok(());
                }
                let measure = Object::Dictionary(new_measure_dictionary(values));
                edit.update_annotation(index, annotation_index, move |dict| {
                    dict.insert("Measure", measure);
                })
            }
        }
        Some(Object::Dictionary(mut dict)) => {
            apply_entries(&mut dict, values);
            if is_empty_measure(&dict) {
                edit.update_annotation(index, annotation_index, |dict| {
                    dict.remove(b"Measure");
                })
            } else {
                let measure = Object::Dictionary(dict);
                edit.update_annotation(index, annotation_index, move |dict| {
                    dict.insert("Measure", measure);
                })
            }
        }
        Some(_) => {
            if values.iter().all(Option::is_none) {
                return Ok(());
            }
            let measure = Object::Dictionary(new_measure_dictionary(values));
            edit.update_annotation(index, annotation_index, move |dict| {
                dict.insert("Measure", measure);
            })
        }
    }
}

impl MutableDocument {
    /// Set or clear a page's rectilinear measure arrays (§12.9.1 Tables
    /// 267-268).
    ///
    /// `Some` writes the modeled `/X`, `/Y`, `/D`, `/A`, `/T`, `/S`, `/O`
    /// and `/CYX` entries and removes any modeled entry whose array is empty
    /// or optional value is `None`. Existing `/R`, `/Type`, `/Subtype` and
    /// unrelated `/Measure` entries are preserved; when no `/Measure`
    /// dictionary exists, a new one is created with `/Type /Measure` and
    /// `/Subtype /RL`. `None` removes only the modeled entries, removing
    /// `/Measure` when nothing remains. Validation happens before the overlay
    /// changes, so a refused value leaves the edit untouched.
    pub fn set_page_rectilinear_measure(
        &mut self,
        index: usize,
        measure: Option<&RectilinearMeasure>,
    ) -> Result<()> {
        let values = match measure {
            Some(measure) => modeled_entries(measure)?,
            None => [None, None, None, None, None, None, None, None],
        };
        update_page_measure(self, index, &values)
    }

    /// Remove a page's rectilinear measure array entries, preserving its
    /// `/R` scale ratio and unrelated `/Measure` entries.
    pub fn clear_page_rectilinear_measure(&mut self, index: usize) -> Result<()> {
        let values = [None, None, None, None, None, None, None, None];
        update_page_measure(self, index, &values)
    }

    /// Set or clear one annotation's rectilinear measure arrays (§12.9.1).
    ///
    /// `Some` writes the modeled entries on an annotation `/Measure`
    /// dictionary, preserving existing `/R`, `/Type`, `/Subtype` and
    /// unrelated entries; a new measure dictionary gets `/Type /Measure` and
    /// `/Subtype /RL`. `None` removes only the modeled entries and removes
    /// `/Measure` when nothing remains. The target must be an annotation
    /// dictionary; validation happens before the annotation changes.
    pub fn set_page_annotation_rectilinear_measure(
        &mut self,
        index: usize,
        annotation_index: usize,
        measure: Option<&RectilinearMeasure>,
    ) -> Result<()> {
        let values = match measure {
            Some(measure) => modeled_entries(measure)?,
            None => [None, None, None, None, None, None, None, None],
        };
        update_annotation_measure(self, index, annotation_index, &values)
    }

    /// Remove one annotation's rectilinear measure array entries, preserving
    /// its `/R` scale ratio and unrelated `/Measure` and annotation entries.
    pub fn clear_page_annotation_rectilinear_measure(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        let values = [None, None, None, None, None, None, None, None];
        update_annotation_measure(self, index, annotation_index, &values)
    }
}
