//! Page prepress readers for `/BoxColorInfo` and `/SeparationInfo`.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{
    BoxColorInfo, BoxStyle, MAX_PREPRESS_ENTRIES, MAX_PREPRESS_TEXT_BYTES, SeparationInfo,
    validate_color_space,
};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl Document {
    fn page_dict_entry(&self, index: usize, key: &[u8]) -> Result<Option<Object>> {
        let Some(id) = self.page_object_id(index)? else {
            return Ok(None);
        };
        let value = self.with_object(id, |object| {
            let Some(dict) = object.as_dict() else {
                return Err(Error::malformed("the page object is not a dictionary"));
            };
            Ok(match dict.get(key) {
                None => None,
                Some(Object::Reference(id)) => Some(Object::Reference(*id)),
                Some(value) => Some(value.clone()),
            })
        })?;
        match value {
            Some(Object::Reference(id)) => Ok(Some(self.get_object(id)?)),
            other => Ok(other),
        }
    }

    fn parse_box_style(&self, dict: &Dictionary) -> Result<BoxStyle> {
        if dict.entries().len() > MAX_PREPRESS_ENTRIES {
            return Err(Error::TooMany {
                what: "a box style dictionary's entries",
                limit: MAX_PREPRESS_ENTRIES,
            });
        }
        let number = |value: &Object| -> Result<f64> {
            match self.resolve_shallow(Some(value))? {
                Some(Object::Integer(number)) => Ok(number as f64),
                Some(Object::Real(number)) => Ok(number),
                _ => Err(Error::malformed("a box style entry must be a number")),
            }
        };
        let color = match dict.get(b"C") {
            None => [0.0, 0.0, 0.0],
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Null) | None => [0.0, 0.0, 0.0],
                Some(Object::Array(items)) => {
                    if items.len() != 3 {
                        return Err(Error::malformed(
                            "a box style /C must be an array of three numbers",
                        ));
                    }
                    let mut color = [0.0; 3];
                    for (slot, item) in color.iter_mut().zip(&items) {
                        let component = number(item)?;
                        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
                            return Err(Error::malformed(
                                "a box style /C component must be finite and between 0 and 1",
                            ));
                        }
                        *slot = component;
                    }
                    color
                }
                _ => {
                    return Err(Error::malformed(
                        "a box style /C must be an array of three numbers",
                    ));
                }
            },
        };
        let width = match dict.get(b"W") {
            None => 1.0,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Null) | None => 1.0,
                Some(_) => {
                    let width = number(value)?;
                    if !width.is_finite() || width < 0.0 {
                        return Err(Error::malformed(
                            "a box style /W width must be finite and non-negative",
                        ));
                    }
                    width
                }
            },
        };
        let style = match dict.get(b"S") {
            None => String::from("S"),
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Null) | None => String::from("S"),
                Some(Object::Name(name)) => {
                    if name.is_empty() || name.len() > MAX_PREPRESS_TEXT_BYTES {
                        return Err(Error::malformed(
                            "a box style /S name must be non-empty and at most 4096 bytes",
                        ));
                    }
                    String::from_utf8_lossy(&name).into_owned()
                }
                _ => return Err(Error::malformed("a box style /S must be a name")),
            },
        };
        let dash = match dict.get(b"D") {
            None => vec![3.0],
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Null) | None => vec![3.0],
                Some(Object::Array(items)) => {
                    if items.len() > MAX_PREPRESS_ENTRIES {
                        return Err(Error::TooMany {
                            what: "a box style /D dash array",
                            limit: MAX_PREPRESS_ENTRIES,
                        });
                    }
                    let mut dash = Vec::with_capacity(items.len());
                    for item in &items {
                        let value = number(item)?;
                        if !value.is_finite() || value < 0.0 {
                            return Err(Error::malformed(
                                "a box style /D dash entry must be finite and non-negative",
                            ));
                        }
                        dash.push(value);
                    }
                    dash
                }
                _ => {
                    return Err(Error::malformed(
                        "a box style /D must be an array of numbers",
                    ));
                }
            },
        };
        Ok(BoxStyle {
            color,
            width,
            style,
            dash,
        })
    }

    fn parse_box_style_entry(&self, value: Option<&Object>) -> Result<Option<BoxStyle>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let Some(resolved) = self.resolve_shallow(Some(value))? else {
            return Ok(None);
        };
        match resolved {
            Object::Null => Ok(None),
            Object::Dictionary(dict) => Ok(Some(self.parse_box_style(&dict)?)),
            _ => Err(Error::malformed(
                "a page box colour entry must be a dictionary",
            )),
        }
    }

    /// Read page `index`'s `/BoxColorInfo` dictionary (§14.11.2.2 Table 396).
    ///
    /// Returns `None` when the entry is absent or null. A non-dictionary
    /// entry, a non-dictionary box style, more than 4096 dictionary entries,
    /// a `/C` array whose length is not three, a non-finite or out-of-range
    /// colour component, a negative or non-finite `/W` width, a non-name `/S`
    /// or a non-array or non-finite `/D` dash array is refused.
    pub fn page_box_color_info(&self, index: usize) -> Result<Option<BoxColorInfo>> {
        let Some(value) = self.page_dict_entry(index, b"BoxColorInfo")? else {
            return Ok(None);
        };
        let dict = match value {
            Object::Null => return Ok(None),
            Object::Dictionary(dict) => dict,
            _ => return Err(Error::malformed("/BoxColorInfo must be a dictionary")),
        };
        if dict.entries().len() > MAX_PREPRESS_ENTRIES {
            return Err(Error::TooMany {
                what: "a page /BoxColorInfo dictionary's entries",
                limit: MAX_PREPRESS_ENTRIES,
            });
        }
        Ok(Some(BoxColorInfo {
            media_box: self.parse_box_style_entry(dict.get(b"MediaBox"))?,
            crop_box: self.parse_box_style_entry(dict.get(b"CropBox"))?,
            bleed_box: self.parse_box_style_entry(dict.get(b"BleedBox"))?,
            trim_box: self.parse_box_style_entry(dict.get(b"TrimBox"))?,
            art_box: self.parse_box_style_entry(dict.get(b"ArtBox"))?,
        }))
    }

    /// Read page `index`'s `/SeparationInfo` dictionary (§14.11.4 Table 400).
    ///
    /// Returns `None` when the entry is absent or null. A non-dictionary
    /// entry, more than 4096 entries, a missing `/Pages` array, more than
    /// 4096 page references, a `/Pages` entry that is not an indirect
    /// reference to an existing page, a missing or non-name/non-string
    /// `/DeviceColorant`, or a malformed or over-cap `/ColorSpace` array is
    /// refused.
    pub fn page_separation_info(&self, index: usize) -> Result<Option<SeparationInfo>> {
        let Some(value) = self.page_dict_entry(index, b"SeparationInfo")? else {
            return Ok(None);
        };
        let dict = match value {
            Object::Null => return Ok(None),
            Object::Dictionary(dict) => dict,
            _ => return Err(Error::malformed("/SeparationInfo must be a dictionary")),
        };
        if dict.entries().len() > MAX_PREPRESS_ENTRIES {
            return Err(Error::TooMany {
                what: "a page /SeparationInfo dictionary's entries",
                limit: MAX_PREPRESS_ENTRIES,
            });
        }
        let pages_value = dict
            .get(b"Pages")
            .ok_or_else(|| Error::malformed("a separation dictionary is missing /Pages"))?;
        let pages = match self.resolve_shallow(Some(pages_value))? {
            Some(Object::Array(items)) => items,
            Some(Object::Null) | None => Vec::new(),
            _ => return Err(Error::malformed("a separation /Pages must be an array")),
        };
        if pages.is_empty() {
            return Err(Error::malformed(
                "a separation /Pages array must not be empty",
            ));
        }
        if pages.len() > MAX_PREPRESS_ENTRIES {
            return Err(Error::TooMany {
                what: "a separation /Pages array",
                limit: MAX_PREPRESS_ENTRIES,
            });
        }
        let page_indices = self.with_page_indices(|index_of| {
            let mut page_indices = Vec::with_capacity(pages.len());
            for item in &pages {
                let Object::Reference(id) = item else {
                    return Err(Error::malformed(
                        "a separation /Pages entry must be an indirect page reference",
                    ));
                };
                let Some(position) = index_of.get(id) else {
                    return Err(Error::malformed(
                        "a separation /Pages entry does not reference an existing page",
                    ));
                };
                page_indices.push(*position);
            }
            Ok(page_indices)
        })?;
        let colorant_value = dict.get(b"DeviceColorant").ok_or_else(|| {
            Error::malformed("a separation dictionary is missing /DeviceColorant")
        })?;
        let device_colorant = match self.resolve_shallow(Some(colorant_value))? {
            Some(Object::Name(name)) => {
                if name.is_empty() || name.len() > MAX_PREPRESS_TEXT_BYTES {
                    return Err(Error::malformed(
                        "a separation /DeviceColorant must be non-empty and at most 4096 bytes",
                    ));
                }
                String::from_utf8_lossy(&name).into_owned()
            }
            Some(Object::String(text)) => {
                let text = crate::caps::text(&text)?;
                if text.is_empty() {
                    return Err(Error::malformed(
                        "a separation /DeviceColorant must not be empty",
                    ));
                }
                text
            }
            _ => {
                return Err(Error::malformed(
                    "a separation /DeviceColorant must be a name or string",
                ));
            }
        };
        let color_space = match dict.get(b"ColorSpace") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Null) | None => None,
                Some(Object::Array(items)) => {
                    validate_color_space(&items, |object| {
                        Ok(self.resolve_shallow(Some(object))?.unwrap_or(Object::Null))
                    })?;
                    Some(items)
                }
                _ => {
                    return Err(Error::malformed(
                        "a separation /ColorSpace must be an array",
                    ));
                }
            },
        };
        Ok(Some(SeparationInfo {
            pages: page_indices,
            device_colorant,
            color_space,
        }))
    }
}
