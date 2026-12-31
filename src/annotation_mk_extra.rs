//! Widget `/MK` icon fit, caption position and caption/icon entries
//! (§12.5.6.19, Table 192; §12.7.8.2, Table 250).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Scale-when names accepted by an icon fit dictionary's `/SW` entry.
pub(crate) const ICON_FIT_SCALE_WHEN: [&str; 4] = ["A", "B", "S", "N"];

/// Scale-type names accepted by an icon fit dictionary's `/S` entry.
pub(crate) const ICON_FIT_SCALE_TYPES: [&str; 2] = ["A", "P"];

/// Caption position codes accepted by a widget's `/MK /TP` entry (Table 192):
/// 0 no icon, 1 no caption, 2 below, 3 above, 4 right, 5 left, 6 overlaid.
pub(crate) const WIDGET_CAPTION_POSITIONS: [i64; 7] = [0, 1, 2, 3, 4, 5, 6];

/// Most entries one widget `/MK` or `/MK /IF` dictionary may carry.
pub(crate) const MAX_MK_ENTRIES: usize = 4096;

/// One widget annotation's `/MK /IF` icon fit dictionary (§12.5.6.19
/// Table 192, §12.7.8.2 Table 250).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnotationIconFit {
    /// `/IF /SW`, when the icon is scaled: `A` always, `B` only when bigger,
    /// `S` only when smaller or `N` never.
    pub scale_when: Option<String>,
    /// `/IF /S`, how the icon is scaled: `A` anamorphic or `P` proportional.
    pub scale_type: Option<String>,
    /// `/IF /A`, the fraction of leftover space at the left and bottom of the
    /// icon as two numbers in `0.0..=1.0` separated by whitespace, for example
    /// `0.5 0.5`.
    pub alignment: Option<String>,
    /// `/IF /FB`, whether the border line width is ignored when fitting.
    pub fit_bounds: Option<bool>,
}

/// One widget annotation's modelled `/MK` push-button entries (§12.5.6.19
/// Table 192), alongside the rotation and colours read by
/// [`Document::page_annotation_appearance_characteristics`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetAppearanceEntries {
    /// `/MK /TP`, the caption position code in `0..=6`.
    pub caption_position: Option<i64>,
    /// `/MK /IF`, the icon fit dictionary.
    pub icon_fit: Option<AnnotationIconFit>,
    /// `/MK /RC`, the rollover caption text.
    pub rollover_caption: Option<String>,
    /// `/MK /AC`, the down caption text.
    pub down_caption: Option<String>,
    /// `/MK /I`, the normal icon form XObject reference.
    pub normal_icon: Option<ObjectId>,
    /// `/MK /RI`, the rollover icon form XObject reference.
    pub rollover_icon: Option<ObjectId>,
    /// `/MK /IX`, the down icon form XObject reference.
    pub down_icon: Option<ObjectId>,
}

fn read_text(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
        _ => Err(Error::malformed(what)),
    }
}

fn read_name(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    allowed: &[&str],
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Name(name)) => {
            let text = crate::caps::bytes(&name)?;
            if allowed.contains(&text.as_str()) {
                Ok(Some(text))
            } else {
                Err(Error::malformed(what))
            }
        }
        _ => Err(Error::malformed(what)),
    }
}

fn read_alignment(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"A") else {
        return Ok(None);
    };
    let resolved = document.resolve_shallow(Some(value))?;
    let Some(Object::Array(items)) = resolved else {
        return match resolved {
            None | Some(Object::Null) => Ok(None),
            _ => Err(Error::malformed(
                "an annotation /MK /IF /A must be an array of two numbers in 0..=1",
            )),
        };
    };
    if items.len() != 2 {
        return Err(Error::malformed(
            "an annotation /MK /IF /A must be an array of two numbers in 0..=1",
        ));
    }
    let mut numbers = [0.0; 2];
    for (slot, item) in numbers.iter_mut().zip(&items) {
        *slot = match document.resolve_shallow(Some(item))? {
            Some(Object::Integer(number)) => number as f64,
            Some(Object::Real(number)) if number.is_finite() => number,
            _ => {
                return Err(Error::malformed(
                    "an annotation /MK /IF /A must be an array of two numbers in 0..=1",
                ));
            }
        };
        if !(0.0..=1.0).contains(slot) {
            return Err(Error::malformed(
                "an annotation /MK /IF /A must be an array of two numbers in 0..=1",
            ));
        }
    }
    Ok(Some(format!("{} {}", numbers[0], numbers[1])))
}

fn read_icon(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match value {
        Object::Null => Ok(None),
        Object::Reference(id) => match document.get_object(*id)? {
            Object::Stream(_) => Ok(Some(*id)),
            Object::Null => Ok(None),
            _ => Err(Error::malformed(
                "an annotation /MK icon must be an indirect stream reference",
            )),
        },
        _ => Err(Error::malformed(
            "an annotation /MK icon must be an indirect stream reference",
        )),
    }
}

fn read_icon_fit(document: &Document, mk: &Dictionary) -> Result<Option<AnnotationIconFit>> {
    let Some(value) = mk.get(b"IF") else {
        return Ok(None);
    };
    let resolved = document.resolve_shallow(Some(value))?;
    let Some(Object::Dictionary(fit)) = resolved else {
        return match resolved {
            None | Some(Object::Null) => Ok(None),
            _ => Err(Error::malformed(
                "an annotation /MK /IF must be a dictionary",
            )),
        };
    };
    if fit.entries().len() > MAX_MK_ENTRIES {
        return Err(Error::TooMany {
            what: "an annotation /MK /IF dictionary's entries",
            limit: MAX_MK_ENTRIES,
        });
    }
    let scale_when = read_name(
        document,
        &fit,
        b"SW",
        &ICON_FIT_SCALE_WHEN,
        "an annotation /MK /IF /SW must be A, B, S or N",
    )?;
    let scale_type = read_name(
        document,
        &fit,
        b"S",
        &ICON_FIT_SCALE_TYPES,
        "an annotation /MK /IF /S must be A or P",
    )?;
    let alignment = read_alignment(document, &fit)?;
    let fit_bounds = match fit.get(b"FB") {
        None => None,
        Some(value) => match document.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => None,
            Some(Object::Boolean(flag)) => Some(flag),
            _ => {
                return Err(Error::malformed(
                    "an annotation /MK /IF /FB must be a boolean",
                ));
            }
        },
    };
    Ok(Some(AnnotationIconFit {
        scale_when,
        scale_type,
        alignment,
        fit_bounds,
    }))
}

impl Document {
    /// The modelled widget `/MK` push-button entries of the page's
    /// annotations, in `/Annots` order.
    ///
    /// An annotation with no `/MK` dictionary (or a null `/MK`) contributes
    /// `None`; a `/MK` dictionary with none of the modelled entries contributes
    /// `Some(WidgetAppearanceEntries::default())`. `/R`, `/BC`, `/BG` and `/CA`
    /// are read by [`Document::page_annotation_appearance_characteristics`].
    /// Caption text and names are bounded by the crate's text cap, `/TP` must
    /// be an integer in `0..=6`, and icon entries must be indirect references
    /// to streams; anything else is refused as malformed.
    pub fn page_annotation_mk_entries(
        &self,
        index: usize,
    ) -> Result<Vec<Option<WidgetAppearanceEntries>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let Some(value) = dict.get(b"MK") else {
                out.push(None);
                continue;
            };
            let resolved = self.resolve_shallow(Some(value))?;
            let mk = match resolved {
                None | Some(Object::Null) => {
                    out.push(None);
                    continue;
                }
                Some(Object::Dictionary(mk)) => mk,
                _ => return Err(Error::malformed("annotation /MK must be a dictionary")),
            };
            if mk.entries().len() > MAX_MK_ENTRIES {
                return Err(Error::TooMany {
                    what: "an annotation /MK dictionary's entries",
                    limit: MAX_MK_ENTRIES,
                });
            }
            let caption_position = match mk.get(b"TP") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::Integer(position))
                        if WIDGET_CAPTION_POSITIONS.contains(&position) =>
                    {
                        Some(position)
                    }
                    _ => {
                        return Err(Error::malformed(
                            "annotation /MK /TP must be an integer from 0 to 6",
                        ));
                    }
                },
            };
            let icon_fit = read_icon_fit(self, &mk)?;
            let rollover_caption =
                read_text(self, &mk, b"RC", "an annotation /MK /RC must be a string")?;
            let down_caption =
                read_text(self, &mk, b"AC", "an annotation /MK /AC must be a string")?;
            let normal_icon = read_icon(self, &mk, b"I")?;
            let rollover_icon = read_icon(self, &mk, b"RI")?;
            let down_icon = read_icon(self, &mk, b"IX")?;
            out.push(Some(WidgetAppearanceEntries {
                caption_position,
                icon_fit,
                rollover_caption,
                down_caption,
                normal_icon,
                rollover_icon,
                down_icon,
            }));
        }
        Ok(out)
    }
}
