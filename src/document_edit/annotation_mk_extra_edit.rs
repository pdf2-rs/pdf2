//! Widget `/MK` icon fit, caption position and caption/icon authoring
//! (§12.5.6.19, Table 192; §12.7.8.2, Table 250).

use alloc::vec;

use super::authoring_text::{name_bytes, name_object, text_object};
use crate::annotation_mk_extra::{
    AnnotationIconFit, ICON_FIT_SCALE_TYPES, ICON_FIT_SCALE_WHEN, MAX_MK_ENTRIES,
    WIDGET_CAPTION_POSITIONS, WidgetAppearanceEntries,
};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MODELED_KEYS: [&[u8]; 7] = [b"TP", b"IF", b"RC", b"AC", b"I", b"RI", b"IX"];

fn fit_name(value: &str, allowed: &[&str], what: &'static str) -> Result<()> {
    let _ = name_bytes(value, what)?;
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(Error::malformed(what))
    }
}

fn alignment_numbers(text: &str) -> Result<[f64; 2]> {
    crate::caps::check_text(text)?;
    let trimmed = text.trim();
    let trimmed = trimmed
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(trimmed);
    let mut numbers = [0.0; 2];
    let mut count = 0usize;
    for part in trimmed.split(|character: char| character.is_ascii_whitespace() || character == ',')
    {
        if part.is_empty() {
            continue;
        }
        if count == 2 {
            return Err(Error::malformed(
                "an annotation /MK /IF /A alignment needs two numbers in 0..=1",
            ));
        }
        let number = part.parse::<f64>().map_err(|_| {
            Error::malformed("an annotation /MK /IF /A alignment needs two numbers in 0..=1")
        })?;
        if !number.is_finite() || !(0.0..=1.0).contains(&number) {
            return Err(Error::malformed(
                "an annotation /MK /IF /A alignment needs two numbers in 0..=1",
            ));
        }
        numbers[count] = number;
        count += 1;
    }
    if count != 2 {
        return Err(Error::malformed(
            "an annotation /MK /IF /A alignment needs two numbers in 0..=1",
        ));
    }
    Ok(numbers)
}

fn icon_fit_dictionary(icon_fit: &AnnotationIconFit) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    if let Some(value) = &icon_fit.scale_when {
        fit_name(
            value,
            &ICON_FIT_SCALE_WHEN,
            "an annotation /MK /IF /SW must be A, B, S or N",
        )?;
        dict.insert(
            "SW",
            name_object(value, "an annotation /MK /IF /SW must not be empty")?,
        );
    }
    if let Some(value) = &icon_fit.scale_type {
        fit_name(
            value,
            &ICON_FIT_SCALE_TYPES,
            "an annotation /MK /IF /S must be A or P",
        )?;
        dict.insert(
            "S",
            name_object(value, "an annotation /MK /IF /S must not be empty")?,
        );
    }
    if let Some(alignment) = &icon_fit.alignment {
        let [x, y] = alignment_numbers(alignment)?;
        dict.insert("A", Object::Array(vec![Object::Real(x), Object::Real(y)]));
    }
    if let Some(flag) = icon_fit.fit_bounds {
        dict.insert("FB", Object::Boolean(flag));
    }
    Ok(dict)
}

impl MutableDocument {
    /// Set or clear one annotation's modelled widget `/MK` entries
    /// (§12.5.6.19 Table 192).
    ///
    /// The modelled entries are `/TP` caption position (`0..=6`), `/IF` icon
    /// fit, `/RC` rollover caption, `/AC` down caption and the `/I`, `/RI` and
    /// `/IX` icon stream references. Existing `/MK /R`, `/BC`, `/BG`, `/CA`
    /// and unrelated `/MK` entries are preserved; `None` removes only the
    /// modelled entries, and `/MK` is removed when nothing remains. Every
    /// value is validated before the annotation changes, icon references must
    /// point at streams, and text and names are bounded by the crate's text
    /// cap.
    pub fn set_page_annotation_mk_entries(
        &mut self,
        index: usize,
        annotation_index: usize,
        entries: Option<&WidgetAppearanceEntries>,
    ) -> Result<()> {
        let prepared = match entries {
            Some(entries) => {
                let caption_position = match entries.caption_position {
                    Some(position) if WIDGET_CAPTION_POSITIONS.contains(&position) => {
                        Some(position)
                    }
                    Some(_) => {
                        return Err(Error::malformed(
                            "annotation /MK /TP must be an integer from 0 to 6",
                        ));
                    }
                    None => None,
                };
                let icon_fit = entries
                    .icon_fit
                    .as_ref()
                    .map(icon_fit_dictionary)
                    .transpose()?;
                let rollover_caption = entries
                    .rollover_caption
                    .as_deref()
                    .map(text_object)
                    .transpose()?;
                let down_caption = entries
                    .down_caption
                    .as_deref()
                    .map(text_object)
                    .transpose()?;
                for id in [
                    entries.normal_icon,
                    entries.rollover_icon,
                    entries.down_icon,
                ]
                .into_iter()
                .flatten()
                {
                    match self.get_object(id)? {
                        Object::Stream(_) => {}
                        _ => {
                            return Err(Error::malformed(
                                "an annotation /MK icon must be an indirect stream reference",
                            ));
                        }
                    }
                }
                Some((
                    caption_position,
                    icon_fit,
                    rollover_caption,
                    down_caption,
                    entries.normal_icon,
                    entries.rollover_icon,
                    entries.down_icon,
                ))
            }
            None => None,
        };
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        let item = items
            .get(annotation_index)
            .cloned()
            .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
        let (id, mut dict) = match item {
            Object::Reference(id) => {
                let dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                (Some(id), dict)
            }
            Object::Dictionary(dict) => (None, dict),
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        };
        let mut mk = match dict.get(b"MK").cloned() {
            None | Some(Object::Null) => Dictionary::new(),
            Some(value) => match self.resolve(Some(&value))? {
                None | Some(Object::Null) => Dictionary::new(),
                Some(Object::Dictionary(mk)) => mk,
                _ => return Err(Error::malformed("annotation /MK must be a dictionary")),
            },
        };
        if mk.entries().len() > MAX_MK_ENTRIES {
            return Err(Error::TooMany {
                what: "an annotation /MK dictionary's entries",
                limit: MAX_MK_ENTRIES,
            });
        }
        for key in MODELED_KEYS {
            mk.remove(key);
        }
        if let Some((
            caption_position,
            icon_fit,
            rollover_caption,
            down_caption,
            normal_icon,
            rollover_icon,
            down_icon,
        )) = prepared
        {
            if let Some(position) = caption_position {
                mk.insert("TP", Object::Integer(position));
            }
            if let Some(icon_fit) = icon_fit {
                mk.insert("IF", Object::Dictionary(icon_fit));
            }
            if let Some(caption) = rollover_caption {
                mk.insert("RC", caption);
            }
            if let Some(caption) = down_caption {
                mk.insert("AC", caption);
            }
            if let Some(id) = normal_icon {
                mk.insert("I", Object::Reference(id));
            }
            if let Some(id) = rollover_icon {
                mk.insert("RI", Object::Reference(id));
            }
            if let Some(id) = down_icon {
                mk.insert("IX", Object::Reference(id));
            }
        }
        if mk.entries().len() > MAX_MK_ENTRIES {
            return Err(Error::TooMany {
                what: "an annotation /MK dictionary's entries",
                limit: MAX_MK_ENTRIES,
            });
        }
        if mk.entries().is_empty() {
            dict.remove(b"MK");
        } else {
            dict.insert("MK", Object::Dictionary(mk));
        }
        match id {
            Some(id) => self.set_object(id, Object::Dictionary(dict)),
            None => {
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
        }
        Ok(())
    }
}
