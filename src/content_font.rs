//! Fast paths for simple text fonts whose dictionary is already in the cache.
//!
//! The regular font reader resolves and clones the whole `/Font` resource
//! dictionary and the font dictionary on every page. Most documents use a
//! direct `/Encoding` name and no indirect width tables, so the same font can
//! be read from a borrowed dictionary; anything unusual falls back to the
//! owned path unchanged.

use super::{Font, SimpleWidths, TextInterpreter};
use crate::encoding::Encoding;
use crate::error::Result;
use crate::object::{Dictionary, Object};

use alloc::vec::Vec;

impl TextInterpreter<'_> {
    /// The page's `/Font` resource named `name`, without cloning the resource
    /// dictionary when it is a direct dictionary or already cached.
    pub(super) fn font_resource(&self, name: &[u8]) -> Result<Option<Object>> {
        let Some(fonts) = self.resources.and_then(|resources| resources.get(b"Font")) else {
            return Ok(None);
        };
        match fonts {
            Object::Dictionary(fonts) => Ok(fonts.get(name).cloned()),
            Object::Reference(id) => self.document.with_object(*id, |object| match object {
                Object::Dictionary(fonts) => Ok(fonts.get(name).cloned()),
                _ => Ok(None),
            }),
            // Preserve the errors `resolve` reports for malformed dictionaries.
            _ => match self.document.resolve(Some(fonts))?.unwrap_or(Object::Null) {
                Object::Dictionary(fonts) => Ok(fonts.get(name).cloned()),
                _ => Ok(None),
            },
        }
    }

    /// Parse `font` as a simple font from its borrowed dictionary. Returns
    /// `None` when the font needs the general reader (composite fonts,
    /// indirect fields, or malformed values that the reader reports).
    pub(super) fn borrowed_simple_font(&self, font: &Object) -> Result<Option<Font>> {
        match font {
            Object::Dictionary(dict) => self.simple_font_dict_borrowed(dict),
            Object::Reference(id) => self.document.with_object(*id, |object| match object {
                Object::Dictionary(dict) => self.simple_font_dict_borrowed(dict),
                _ => Ok(None),
            }),
            _ => Ok(None),
        }
    }

    fn simple_font_dict_borrowed(&self, dict: &Dictionary) -> Result<Option<Font>> {
        if let Some(Object::Name(subtype)) = dict.get(b"Subtype")
            && subtype == b"Type0"
        {
            return Ok(None);
        }
        let Some(encoding) = Self::encoding_of_borrowed(dict) else {
            return Ok(None);
        };
        let Some(widths) = Self::simple_widths_borrowed(dict) else {
            return Ok(None);
        };
        Ok(Some(Font::Simple { encoding, widths }))
    }

    fn encoding_of_borrowed(dict: &Dictionary) -> Option<Encoding> {
        let Some(encoding_object) = dict.get(b"Encoding") else {
            return Some(Encoding::standard());
        };
        match encoding_object {
            Object::Null => Some(Encoding::standard()),
            Object::Name(name) => Some(Encoding::from_name(name)),
            Object::Dictionary(encoding) => {
                let mut table = match encoding.get(b"BaseEncoding") {
                    Some(Object::Name(base)) => Encoding::from_name(base),
                    _ => Encoding::standard(),
                };
                match encoding.get(b"Differences") {
                    None => {}
                    Some(Object::Array(items)) => {
                        if table.apply_differences(items).is_err() {
                            return None;
                        }
                    }
                    Some(_) => return None,
                }
                Some(table)
            }
            _ => None,
        }
    }

    fn simple_widths_borrowed(dict: &Dictionary) -> Option<Option<SimpleWidths>> {
        let first = match dict.get(b"FirstChar") {
            Some(Object::Integer(first)) => *first,
            _ => 0,
        };
        let missing = match dict.get(b"FontDescriptor") {
            None => 0.0,
            Some(Object::Dictionary(descriptor)) => descriptor
                .get(b"MissingWidth")
                .and_then(Object::as_real)
                .unwrap_or(0.0),
            Some(Object::Reference(_) | Object::Array(_)) => return None,
            Some(_) => 0.0,
        };
        let mut widths = Vec::new();
        match dict.get(b"Widths") {
            None => {}
            Some(Object::Array(entries)) => {
                widths.reserve(entries.len());
                for entry in entries {
                    if matches!(
                        entry,
                        Object::Reference(_) | Object::Array(_) | Object::Stream(_)
                    ) {
                        return None;
                    }
                    widths.push(entry.as_real().unwrap_or(0.0));
                }
            }
            Some(Object::Reference(_)) => return None,
            Some(_) => {}
        }
        let stated = missing > 0.0 || widths.iter().any(|width| *width != 0.0);
        Some(stated.then_some(SimpleWidths {
            first,
            widths,
            missing,
        }))
    }
}
