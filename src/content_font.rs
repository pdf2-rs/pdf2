//! Fast paths for simple text fonts whose dictionary is already in the cache.
//!
//! The regular font reader resolves and clones the whole `/Font` resource
//! dictionary and the font dictionary on every page. Most documents use a
//! direct `/Encoding` name and no indirect width tables, so the same font can
//! be read from a borrowed dictionary; anything unusual falls back to the
//! owned path unchanged.

use super::{Font, SimpleWidths, TextInterpreter};
use crate::document::Document;
use crate::encoding::Encoding;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

use alloc::sync::Arc;
use alloc::vec::Vec;

/// A `/ToUnicode` stream (`9.10.3`) when the value really names one.
///
/// Streams are indirect objects in PDF, but writers do place a name or another
/// non-stream value here — a frequent one is `/ToUnicode /Identity-H`, which
/// names an encoding rather than a map. That is not a map to parse: the font
/// keeps its encoding's characters instead of refusing the whole page.
pub(super) fn to_unicode_map(
    document: &Document,
    value: Option<&Object>,
) -> Result<Option<crate::cmap::ToUnicode>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let map = match value {
        Object::Reference(id) => match document.get_object(*id)? {
            Object::Stream(_) => crate::cmap::ToUnicode::parse(&document.stream_data(*id)?)?,
            _ => return Ok(None),
        },
        Object::Stream(stream) => crate::cmap::ToUnicode::parse(&document.decode_stream(stream)?)?,
        _ => return Ok(None),
    };
    Ok(Some(map))
}

/// Most entries a simple font's `/Widths` array may hold. The array is capped
/// before any entry is resolved: `Document::resolve` clones every referenced
/// object, so an oversized crafted array must be refused before it pays for
/// its entries.
const MAX_SIMPLE_WIDTHS: usize = 4096;

/// Read a simple font's `/Widths` values: a direct array is borrowed in place
/// and indirect targets are inspected without cloning them.
pub(super) fn read_simple_widths(document: &Document, value: Option<&Object>) -> Result<Vec<f64>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let owned;
    let entries: &[Object] = match value {
        Object::Array(entries) => entries.as_slice(),
        Object::Reference(id) => {
            owned = document.get_object(*id)?;
            match &owned {
                Object::Array(entries) => entries.as_slice(),
                _ => return Ok(Vec::new()),
            }
        }
        _ => return Ok(Vec::new()),
    };
    if entries.len() > MAX_SIMPLE_WIDTHS {
        return Err(Error::TooMany {
            what: "/Widths entries",
            limit: MAX_SIMPLE_WIDTHS,
        });
    }
    let mut widths = Vec::with_capacity(entries.len());
    for entry in entries {
        widths.push(width_number(document, entry)?);
    }
    Ok(widths)
}

/// One `/Widths` entry, borrowing an indirect target instead of cloning it.
fn width_number(document: &Document, entry: &Object) -> Result<f64> {
    match entry {
        Object::Reference(id) => {
            document.with_object(*id, |object| Ok(object.as_real().unwrap_or(0.0)))
        }
        other => Ok(other.as_real().unwrap_or(0.0)),
    }
}

/// One `/Font` resource entry, parsed from a borrowed direct dictionary when it
/// is a simple font and otherwise handed to the owned reader.
enum FontEntry {
    Borrowed(Arc<Font>),
    Reference(ObjectId),
    Owned(Dictionary),
}

impl TextInterpreter<'_> {
    pub(super) fn load_font(&mut self, name: Vec<u8>) -> Result<Arc<Font>> {
        if let Some((_, font)) = self
            .fonts
            .iter()
            .find(|(key, _)| key.as_slice() == name.as_slice())
        {
            return Ok(Arc::clone(font));
        }
        let font = self.read_font(&name)?;
        self.fonts.push((name, Arc::clone(&font)));
        Ok(font)
    }

    fn read_font(&self, name: &[u8]) -> Result<Arc<Font>> {
        let Some(entry) = self.font_resource(name)? else {
            return Err(Error::Malformed {
                what: "content stream selects a font the page does not declare",
                offset: None,
            });
        };
        let (id, font) = match entry {
            FontEntry::Borrowed(font) => return Ok(font),
            FontEntry::Owned(dict) => (None, Arc::new(self.owned_font(&dict)?)),
            FontEntry::Reference(id) => {
                if let Some(font) = self.document.font_cache().borrow().get(id) {
                    return Ok(font);
                }
                let parsed = match self.document.with_object(id, |object| match object {
                    Object::Dictionary(dict) => self.simple_font_dict_borrowed(dict),
                    _ => Ok(None),
                })? {
                    Some(font) => font,
                    None => {
                        let font = self.document.get_object(id)?;
                        let Object::Dictionary(dict) = font else {
                            return Err(Error::malformed("font resource is not a dictionary"));
                        };
                        self.owned_font(&dict)?
                    }
                };
                (Some(id), Arc::new(parsed))
            }
        };
        if let Some(id) = id {
            self.document
                .font_cache()
                .borrow_mut()
                .insert(id, Arc::clone(&font));
        }
        Ok(font)
    }

    /// The page's `/Font` resource named `name`: a direct simple font is parsed
    /// in place and only unusual or indirect entries reach the owned reader.
    fn font_resource(&self, name: &[u8]) -> Result<Option<FontEntry>> {
        let Some(fonts) = self
            .resources
            .as_deref()
            .and_then(|resources| resources.get(b"Font"))
        else {
            return Ok(None);
        };
        let found = |fonts: &Dictionary| match fonts.get(name) {
            Some(entry) => self.font_entry(entry).map(Some),
            None => Ok(None),
        };
        match fonts {
            Object::Dictionary(fonts) => found(fonts),
            Object::Reference(id) => self.document.with_object(*id, |object| match object {
                Object::Dictionary(fonts) => found(fonts),
                _ => Ok(None),
            }),
            _ => Ok(None),
        }
    }

    /// Classify one `/Font` entry, borrowing a direct simple dictionary.
    fn font_entry(&self, entry: &Object) -> Result<FontEntry> {
        match entry {
            Object::Reference(id) => Ok(FontEntry::Reference(*id)),
            Object::Dictionary(dict) => Ok(match self.simple_font_dict_borrowed(dict)? {
                Some(font) => FontEntry::Borrowed(Arc::new(font)),
                None => FontEntry::Owned(dict.clone()),
            }),
            _ => Err(Error::malformed("font resource is not a dictionary")),
        }
    }

    /// Parse an owned font dictionary with the general reader.
    fn owned_font(&self, dict: &Dictionary) -> Result<Font> {
        // A let-chain (`1.88`, edition 2024): the two conditions are one test.
        if let Some(Object::Name(subtype)) = self.document.resolve_shallow(dict.get(b"Subtype"))?
            && subtype == b"Type0"
        {
            self.composite_font(dict)
        } else {
            Ok(Font::Simple {
                encoding: self.encoding_of(dict)?,
                widths: self.simple_widths(dict)?,
                to_unicode: self.simple_to_unicode(dict)?,
            })
        }
    }

    fn simple_font_dict_borrowed(&self, dict: &Dictionary) -> Result<Option<Font>> {
        if let Some(Object::Reference(_)) = dict.get(b"Subtype") {
            return Ok(None);
        }
        if let Some(Object::Name(subtype)) = dict.get(b"Subtype")
            && (subtype == b"Type0" || subtype == b"Type3")
        {
            return Ok(None);
        }
        // A `/ToUnicode` map changes what the codes extract to; the fast path
        // only reads the encoding, so let the general reader take it.
        if dict.get(b"ToUnicode").is_some() {
            return Ok(None);
        }
        let Some(encoding) = Self::encoding_of_borrowed(dict) else {
            return Ok(None);
        };
        let Some(widths) = Self::simple_widths_borrowed(dict) else {
            return Ok(None);
        };
        Ok(Some(Font::Simple {
            encoding,
            widths,
            to_unicode: None,
        }))
    }

    /// A simple font's `/ToUnicode` map (9.10.3), when the dictionary has one.
    fn simple_to_unicode(&self, dict: &Dictionary) -> Result<Option<Arc<crate::cmap::ToUnicode>>> {
        Ok(to_unicode_map(self.document, dict.get(b"ToUnicode"))?.map(Arc::new))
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
                    None | Some(Object::Null) => Encoding::standard(),
                    Some(_) => return None,
                };
                match encoding.get(b"Differences") {
                    None | Some(Object::Null) => {}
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
            Some(Object::Reference(_) | Object::Array(_) | Object::Stream(_)) => return None,
            _ => 0,
        };
        let missing = match dict.get(b"FontDescriptor") {
            None => 0.0,
            Some(Object::Dictionary(descriptor)) => match descriptor.get(b"MissingWidth") {
                Some(Object::Reference(_) | Object::Array(_) | Object::Stream(_)) => return None,
                Some(value) => value.as_real().unwrap_or(0.0),
                None => 0.0,
            },
            Some(Object::Reference(_) | Object::Array(_)) => return None,
            Some(_) => 0.0,
        };
        let mut widths = Vec::new();
        match dict.get(b"Widths") {
            None => {}
            Some(Object::Array(entries)) => {
                if entries.len() > MAX_SIMPLE_WIDTHS {
                    return None;
                }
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
            scale: 1.0,
        }))
    }
}

/// Resolve a font encoding's `/Differences` array and apply it.
///
/// The entry ceiling is checked before the array is walked, and a direct
/// array's entries are resolved one at a time: resolving the array itself
/// recursively resolves a nested direct array, fetching every object it names
/// before `apply_differences` can reject the nested array by shape.
pub(super) fn apply_encoding_differences(
    document: &Document,
    encoding: &mut Encoding,
    value: &Object,
) -> Result<()> {
    if let Object::Array(items) = value
        && items.len() > 4096
    {
        return Err(Error::TooMany {
            what: "/Differences entries",
            limit: 4096,
        });
    }
    match value {
        // A null entry is equivalent to an absent one (7.3.9), so the base
        // encoding stands rather than failing the whole content stream.
        Object::Null => Ok(()),
        Object::Array(items) => {
            let mut checked = Vec::with_capacity(items.len());
            for item in items {
                checked.push(match item {
                    Object::Reference(_) => document
                        .resolve_shallow(Some(item))?
                        .unwrap_or(Object::Null),
                    other => other.clone(),
                });
            }
            encoding.apply_differences(&checked)
        }
        Object::Reference(_) => {
            let resolved = document
                .resolve_shallow(Some(value))?
                .unwrap_or(Object::Null);
            match resolved {
                Object::Null => Ok(()),
                Object::Array(items) => encoding.apply_differences(&items),
                _ => Err(Error::malformed("/Differences must be an array")),
            }
        }
        _ => Err(Error::malformed("/Differences must be an array")),
    }
}
