//! Descriptor lookup and field parsing for [`super::FontDescriptorDetail`].

use alloc::string::String;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::indirect::resolve_chain_with_id;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Page;
use crate::page_inventory::{check_entries, name_text, resolve, resolve_subdict};

use super::{FontDescriptorDetail, FontDescriptorFlags, FontDescriptorStyle};

/// The page's effective `/Resources /Font` dictionary, bounded.
pub(super) fn page_font_dictionary(document: &Document, page: &Page) -> Result<Option<Dictionary>> {
    let fonts = resolve_subdict(
        document,
        page.resources.as_ref(),
        b"Font",
        "a page /Resources /Font dictionary",
    )?;
    if let Some(fonts) = &fonts {
        check_entries(fonts.len(), "page /Font resource entries")?;
    }
    Ok(fonts)
}

/// Read the descriptor detail of one page font dictionary, if it has one.
pub(super) fn descriptor_detail(
    document: &Document,
    name: String,
    font_object: Option<ObjectId>,
    font: &Dictionary,
) -> Result<Option<FontDescriptorDetail>> {
    let Some(found) = descriptor_for_font(document, font)? else {
        return Ok(None);
    };
    read_descriptor(document, name, font_object, found).map(Some)
}

/// A resolved descriptor dictionary and where it was found.
struct FoundDescriptor {
    object: Option<ObjectId>,
    dict: Dictionary,
    descendant: Option<usize>,
}

/// Resolve a font's own descriptor, or a composite descendant's.
fn descriptor_for_font(document: &Document, font: &Dictionary) -> Result<Option<FoundDescriptor>> {
    if let Some(value) = font.get(b"FontDescriptor") {
        let (object, resolved) = resolve_chain_with_id(document, value)?;
        match resolved {
            Object::Null => {}
            Object::Dictionary(dict) => {
                return Ok(Some(FoundDescriptor {
                    object,
                    dict,
                    descendant: None,
                }));
            }
            _ => {
                return Err(Error::malformed(
                    "a font /FontDescriptor entry that is not a dictionary",
                ));
            }
        }
    }
    let Some(value) = font.get(b"DescendantFonts") else {
        return Ok(None);
    };
    let Object::Array(items) = resolve(document, value)? else {
        return Ok(None);
    };
    check_entries(items.len(), "a font's /DescendantFonts entries")?;
    for (index, item) in items.iter().enumerate() {
        let Object::Dictionary(descendant) = resolve(document, item)? else {
            continue;
        };
        let Some(value) = descendant.get(b"FontDescriptor") else {
            continue;
        };
        let (object, resolved) = resolve_chain_with_id(document, value)?;
        match resolved {
            Object::Null => continue,
            Object::Dictionary(dict) => {
                return Ok(Some(FoundDescriptor {
                    object,
                    dict,
                    descendant: Some(index),
                }));
            }
            _ => {
                return Err(Error::malformed(
                    "a font /FontDescriptor entry that is not a dictionary",
                ));
            }
        }
    }
    Ok(None)
}

/// Read all documented fields of one descriptor dictionary.
fn read_descriptor(
    document: &Document,
    name: String,
    font_object: Option<ObjectId>,
    found: FoundDescriptor,
) -> Result<FontDescriptorDetail> {
    let descriptor = &found.dict;
    check_entries(descriptor.len(), "a font descriptor dictionary's entries")?;
    let descriptor_type = name_entry(document, descriptor, b"Type")?;
    if let Some(value) = descriptor_type.as_deref()
        && value != "FontDescriptor"
    {
        return Err(Error::malformed(
            "a font descriptor /Type entry must be FontDescriptor",
        ));
    }
    let font_stretch = name_entry(document, descriptor, b"FontStretch")?;
    if let Some(value) = font_stretch.as_deref()
        && !is_font_stretch(value)
    {
        return Err(Error::malformed(
            "a font descriptor /FontStretch entry must be a standard stretch name",
        ));
    }
    let flags = optional_integer(document, descriptor, b"Flags")?;
    let font_bbox = bbox_entry(document, descriptor)?;
    Ok(FontDescriptorDetail {
        name,
        object: font_object,
        descriptor_object: found.object,
        descendant: found.descendant,
        descriptor_type,
        font_name: name_entry(document, descriptor, b"FontName")?,
        font_family: string_entry(document, descriptor, b"FontFamily")?,
        font_stretch,
        font_weight: number_entry(document, descriptor, b"FontWeight")?,
        flags: flags.map(FontDescriptorFlags::from_bits),
        font_bbox,
        italic_angle: number_entry(document, descriptor, b"ItalicAngle")?,
        ascent: number_entry(document, descriptor, b"Ascent")?,
        descent: number_entry(document, descriptor, b"Descent")?,
        leading: number_entry(document, descriptor, b"Leading")?,
        cap_height: number_entry(document, descriptor, b"CapHeight")?,
        x_height: number_entry(document, descriptor, b"XHeight")?,
        stem_v: number_entry(document, descriptor, b"StemV")?,
        stem_h: number_entry(document, descriptor, b"StemH")?,
        avg_width: number_entry(document, descriptor, b"AvgWidth")?,
        max_width: number_entry(document, descriptor, b"MaxWidth")?,
        missing_width: number_entry(document, descriptor, b"MissingWidth")?,
        font_file: program_reference(document, descriptor, b"FontFile")?,
        font_file2: program_reference(document, descriptor, b"FontFile2")?,
        font_file3: program_reference(document, descriptor, b"FontFile3")?,
        char_set: string_entry(document, descriptor, b"CharSet")?,
        style: style_entry(document, descriptor)?,
    })
}

/// Whether `value` is one of the nine standard `/FontStretch` names.
fn is_font_stretch(value: &str) -> bool {
    matches!(
        value,
        "UltraCondensed"
            | "ExtraCondensed"
            | "Condensed"
            | "SemiCondensed"
            | "Normal"
            | "SemiExpanded"
            | "Expanded"
            | "ExtraExpanded"
            | "UltraExpanded"
    )
}

/// A name entry, refusing non-name non-null values.
fn name_entry(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Name(name) => name_text(&name).map(Some),
        _ => Err(Error::malformed(
            "a font descriptor name entry must be a name",
        )),
    }
}

/// A text-string entry, refusing other types and over-long text.
fn string_entry(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::String(string) => {
            caps::text_named(&string, "a font descriptor text string").map(Some)
        }
        _ => Err(Error::malformed(
            "a font descriptor text entry must be a string",
        )),
    }
}

/// A finite number entry, accepting integers and reals.
fn number_entry(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<f64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Integer(value) => Ok(Some(value as f64)),
        Object::Real(value) if value.is_finite() => Ok(Some(value)),
        _ => Err(Error::malformed(
            "a font descriptor numeric entry must be a finite number",
        )),
    }
}

/// An integer entry, refusing non-integer non-null values.
fn optional_integer(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<i64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Integer(value) => Ok(Some(value)),
        _ => Err(Error::malformed(
            "a font descriptor integer entry must be an integer",
        )),
    }
}

/// `/FontBBox`: exactly four finite numbers.
fn bbox_entry(document: &Document, dict: &Dictionary) -> Result<Option<[f64; 4]>> {
    let Some(value) = dict.get(b"FontBBox") else {
        return Ok(None);
    };
    let items = match resolve(document, value)? {
        Object::Null => return Ok(None),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a font descriptor /FontBBox entry must be an array of four finite numbers",
            ));
        }
    };
    if items.len() != 4 {
        return Err(Error::malformed(
            "a font descriptor /FontBBox entry must be an array of four finite numbers",
        ));
    }
    let mut bbox = [0.0_f64; 4];
    for (slot, item) in bbox.iter_mut().zip(&items) {
        *slot = match resolve(document, item)? {
            Object::Integer(value) => value as f64,
            Object::Real(value) if value.is_finite() => value,
            _ => {
                return Err(Error::malformed(
                    "a font descriptor /FontBBox entry must be an array of four finite numbers",
                ));
            }
        };
    }
    Ok(Some(bbox))
}

/// An indirect reference to a font program stream.
fn program_reference(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let (object, resolved) = resolve_chain_with_id(document, value)?;
    match (object, resolved) {
        (_, Object::Null) => Ok(None),
        (Some(id), Object::Stream(_)) => Ok(Some(id)),
        _ => Err(Error::malformed(
            "a font descriptor font-program entry must be an indirect stream reference",
        )),
    }
}

/// `/Style` dictionary with its optional `/Panose` array.
fn style_entry(
    document: &Document,
    descriptor: &Dictionary,
) -> Result<Option<FontDescriptorStyle>> {
    let Some(value) = descriptor.get(b"Style") else {
        return Ok(None);
    };
    let style = match resolve(document, value)? {
        Object::Null => return Ok(None),
        Object::Dictionary(style) => style,
        _ => {
            return Err(Error::malformed(
                "a font descriptor /Style entry must be a dictionary",
            ));
        }
    };
    check_entries(style.len(), "a font descriptor /Style dictionary's entries")?;
    Ok(Some(FontDescriptorStyle {
        panose: panose_entry(document, &style)?,
    }))
}

/// `/Panose`: ten integers in `0..=255`.
fn panose_entry(document: &Document, style: &Dictionary) -> Result<Option<[u8; 10]>> {
    let Some(value) = style.get(b"Panose") else {
        return Ok(None);
    };
    let items = match resolve(document, value)? {
        Object::Null => return Ok(None),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a font descriptor /Panose entry must be an array of ten integers in 0..=255",
            ));
        }
    };
    if items.len() != 10 {
        return Err(Error::malformed(
            "a font descriptor /Panose entry must be an array of ten integers in 0..=255",
        ));
    }
    let mut panose = [0_u8; 10];
    for (slot, item) in panose.iter_mut().zip(&items) {
        *slot = match resolve(document, item)? {
            Object::Integer(value) if (0..=255).contains(&value) => value as u8,
            _ => {
                return Err(Error::malformed(
                    "a font descriptor /Panose entry must be an array of ten integers in 0..=255",
                ));
            }
        };
    }
    Ok(Some(panose))
}
