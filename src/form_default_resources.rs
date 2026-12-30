//! AcroForm `/DR` default resources read model (§12.7.2, Table 218).
//!
//! A form's `/DA` default appearance string names resource aliases rather
//! than fonts directly; `/AcroForm /DR` binds those aliases to font
//! dictionaries and colour spaces. [`Document::form_default_resources`] reads
//! the `/DR /Font` aliases and `/DR /ColorSpace` names with the same entry
//! caps and malformed-dictionary refusals as the other form readers.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

mod reference;
use reference::{
    Category, ColorValue, Encoding, FontEntry, Shallow, bounded_count, category_entries,
    category_of, color_value, font_entry_snapshot, font_fields, resolve_chain, shallow,
    snapshot_color_category, snapshot_font_category,
};

/// The fourteen standard Type 1 font base names a `MutableDocument` can
/// author as a default font alias without embedding a font program.
const STANDARD_TYPE1_FONTS: [&str; 14] = [
    "Helvetica",
    "Helvetica-Bold",
    "Helvetica-Oblique",
    "Helvetica-BoldOblique",
    "Times-Roman",
    "Times-Bold",
    "Times-Italic",
    "Times-BoldItalic",
    "Courier",
    "Courier-Bold",
    "Courier-Oblique",
    "Courier-BoldOblique",
    "Symbol",
    "ZapfDingbats",
];

/// One `/AcroForm /DR /Font` alias and the font it names (Table 218).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFontResource {
    /// The resource alias the `/DA` string refers to, without the leading `/`.
    pub alias: String,
    /// The font dictionary's indirect object id, or `None` when the font is
    /// stored directly in `/DR /Font`.
    pub object_id: Option<ObjectId>,
    /// The font dictionary's `/Subtype` (for example `Type1` or `TrueType`).
    pub subtype: Option<String>,
    /// The font dictionary's `/BaseFont` name.
    pub base_font: Option<String>,
    /// The `/Encoding` name, or a dictionary's `/BaseEncoding` name.
    pub encoding: Option<String>,
}

/// The `/AcroForm /DR` default resources dictionary (Table 218).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormDefaultResources {
    /// `/DR /Font` aliases in dictionary order.
    pub fonts: Vec<FormFontResource>,
    /// `/DR /ColorSpace` resource names in dictionary order.
    pub color_spaces: Vec<String>,
}

fn resource_name(key: &[u8], what: &'static str) -> Result<String> {
    if key.is_empty() {
        return Err(Error::malformed(what));
    }
    crate::caps::bytes(key)
}

fn resolve_name<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Shallow,
    message: &'static str,
) -> Result<Option<String>> {
    match value {
        Shallow::Missing | Shallow::Null => Ok(None),
        Shallow::Name(name) => Ok(Some(crate::caps::bytes(name)?)),
        Shallow::Reference(id) => {
            resolve_chain(source, &Object::Reference(*id), |object| match object {
                Object::Name(name) => Ok(Some(crate::caps::bytes(name)?)),
                Object::Null => Ok(None),
                _ => Err(Error::malformed(message)),
            })
        }
        Shallow::Other => Err(Error::malformed(message)),
    }
}

fn font_type<S: ObjectSource + ?Sized>(source: &S, value: &Shallow) -> Result<bool> {
    const MESSAGE: &str = "an /AcroForm /DR /Font entry must have /Type /Font";
    match value {
        Shallow::Missing | Shallow::Null => Ok(false),
        Shallow::Name(name) if name.as_slice() == b"Font" => Ok(true),
        Shallow::Reference(id) => {
            resolve_chain(source, &Object::Reference(*id), |object| match object {
                Object::Name(name) if name.as_slice() == b"Font" => Ok(true),
                Object::Null => Ok(false),
                _ => Err(Error::malformed(MESSAGE)),
            })
        }
        _ => Err(Error::malformed(MESSAGE)),
    }
}

fn resolve_base_encoding<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Shallow,
) -> Result<Option<String>> {
    const MESSAGE: &str = "an /AcroForm /DR /Font /Encoding /BaseEncoding must be a name";
    match value {
        Shallow::Missing | Shallow::Null => Ok(None),
        Shallow::Name(name) => Ok(Some(crate::caps::bytes(name)?)),
        Shallow::Reference(id) => {
            resolve_chain(source, &Object::Reference(*id), |object| match object {
                Object::Name(name) => Ok(Some(crate::caps::bytes(name)?)),
                Object::Null => Ok(None),
                _ => Err(Error::malformed(MESSAGE)),
            })
        }
        Shallow::Other => Err(Error::malformed(MESSAGE)),
    }
}

fn resolve_encoding_value<S: ObjectSource + ?Sized>(
    source: &S,
    value: Encoding,
) -> Result<Option<String>> {
    match value {
        Encoding::Missing | Encoding::Null | Encoding::Stream => Ok(None),
        Encoding::Name(name) => Ok(Some(crate::caps::bytes(&name)?)),
        Encoding::Dictionary(base) => resolve_base_encoding(source, &base),
        Encoding::Reference(_) | Encoding::Other => Err(Error::malformed(
            "an /AcroForm /DR /Font /Encoding must be a name or dictionary",
        )),
    }
}

fn resolve_encoding<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Encoding,
) -> Result<Option<String>> {
    match value {
        Encoding::Reference(id) => {
            let terminal = resolve_chain(source, &Object::Reference(*id), |object| {
                Ok(match object {
                    Object::Name(name) => Encoding::Name(name.clone()),
                    Object::Dictionary(dict) => {
                        Encoding::Dictionary(shallow(dict.get(b"BaseEncoding")))
                    }
                    Object::Stream(_) => Encoding::Stream,
                    Object::Null => Encoding::Null,
                    _ => Encoding::Other,
                })
            })?;
            resolve_encoding_value(source, terminal)
        }
        Encoding::Missing | Encoding::Null | Encoding::Stream => Ok(None),
        Encoding::Name(name) => Ok(Some(crate::caps::bytes(name)?)),
        Encoding::Dictionary(base) => resolve_base_encoding(source, base),
        Encoding::Other => resolve_encoding_value(source, Encoding::Other),
    }
}

/// Read one `/DR /Font` entry into the public model, refusing entries that do
/// not carry a font dictionary's shape.
pub(crate) fn font_resource<S: ObjectSource + ?Sized>(
    source: &S,
    alias: String,
    value: &Object,
) -> Result<FormFontResource> {
    font_resource_snapshot(source, alias, &font_entry_snapshot(value))
}

fn font_resource_snapshot<S: ObjectSource + ?Sized>(
    source: &S,
    alias: String,
    entry: &FontEntry,
) -> Result<FormFontResource> {
    const NOT_FONT: &str = "an /AcroForm /DR /Font entry must be a font dictionary";
    let object_id = match entry {
        FontEntry::Reference(id) => Some(*id),
        FontEntry::Dictionary(_) | FontEntry::Other => None,
    };
    let resolved;
    let fields = match entry {
        FontEntry::Dictionary(fields) => fields,
        FontEntry::Reference(id) => {
            resolved = resolve_chain(source, &Object::Reference(*id), |object| {
                Ok(match object {
                    Object::Dictionary(dict) => Some(font_fields(dict)),
                    _ => None,
                })
            })?
            .ok_or_else(|| Error::malformed(NOT_FONT))?;
            &resolved
        }
        FontEntry::Other => return Err(Error::malformed(NOT_FONT)),
    };
    let typed = font_type(source, &fields.type_field)?;
    let subtype = resolve_name(
        source,
        &fields.subtype,
        "an /AcroForm /DR /Font /Subtype must be a name",
    )?;
    if !typed && subtype.is_none() {
        return Err(Error::malformed(NOT_FONT));
    }
    let base_font = resolve_name(
        source,
        &fields.base_font,
        "an /AcroForm /DR /Font /BaseFont must be a name",
    )?;
    let encoding = resolve_encoding(source, &fields.encoding)?;
    Ok(FormFontResource {
        alias,
        object_id,
        subtype,
        base_font,
        encoding,
    })
}

/// Validate an alias for `/DR /Font` authoring and return its bytes.
pub(crate) fn validate_font_alias(alias: &str) -> Result<()> {
    if alias.is_empty() {
        return Err(Error::malformed(
            "an /AcroForm /DR /Font alias must not be empty",
        ));
    }
    crate::caps::check_text(alias)?;
    if !alias
        .bytes()
        .all(|byte| (0x21..=0x7e).contains(&byte) && !b"()<>[]{}/%#".contains(&byte))
    {
        return Err(Error::malformed(
            "an /AcroForm /DR /Font alias must be a simple ASCII PDF name",
        ));
    }
    Ok(())
}

/// Build a standard Type 1 font dictionary for one of the fourteen standard
/// base fonts, matching the Helvetica default the form authoring helpers use.
pub(crate) fn standard_type1_font(base_font: &str) -> Result<Object> {
    if !STANDARD_TYPE1_FONTS.contains(&base_font) {
        return Err(Error::malformed(
            "an /AcroForm /DR /Font standard base font must be one of the 14 standard Type 1 fonts",
        ));
    }
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type1"));
    font.insert("BaseFont", Object::name(base_font));
    if !matches!(base_font, "Symbol" | "ZapfDingbats") {
        font.insert("Encoding", Object::name("WinAnsiEncoding"));
    }
    Ok(Object::Dictionary(font))
}

fn font_entries<S: ObjectSource + ?Sized>(
    source: &S,
    category: Category<FontEntry>,
) -> Result<Vec<FormFontResource>> {
    let entries = category_entries(
        source,
        category,
        "/AcroForm /DR /Font entries",
        "/AcroForm /DR /Font must be a dictionary",
        snapshot_font_category,
    )?;
    let mut seen: BTreeMap<&[u8], ()> = BTreeMap::new();
    let mut out = Vec::with_capacity(entries.len());
    for (key, value) in &entries {
        if seen.insert(key.as_slice(), ()).is_some() {
            return Err(Error::malformed(
                "an /AcroForm /DR /Font alias appears more than once",
            ));
        }
        let alias = resource_name(key, "an /AcroForm /DR /Font alias must not be empty")?;
        out.push(font_resource_snapshot(source, alias, value)?);
    }
    Ok(out)
}

fn color_space_entries<S: ObjectSource + ?Sized>(
    source: &S,
    category: Category<ColorValue>,
) -> Result<Vec<String>> {
    let entries = category_entries(
        source,
        category,
        "/AcroForm /DR /ColorSpace entries",
        "/AcroForm /DR /ColorSpace must be a dictionary",
        snapshot_color_category,
    )?;
    let mut seen: BTreeMap<&[u8], ()> = BTreeMap::new();
    let mut out = Vec::with_capacity(entries.len());
    for (key, value) in &entries {
        if seen.insert(key.as_slice(), ()).is_some() {
            return Err(Error::malformed(
                "an /AcroForm /DR /ColorSpace name appears more than once",
            ));
        }
        let name = resource_name(key, "an /AcroForm /DR /ColorSpace name must not be empty")?;
        let kind = match *value {
            ColorValue::Reference(id) => resolve_chain(source, &Object::Reference(id), |object| {
                Ok(color_value(object))
            })?,
            other => other,
        };
        match kind {
            ColorValue::Name | ColorValue::Array | ColorValue::Dictionary | ColorValue::Stream => {}
            _ => {
                return Err(Error::malformed(
                    "an /AcroForm /DR /ColorSpace entry must be a colour space",
                ));
            }
        }
        out.push(name);
    }
    Ok(out)
}

impl Document {
    /// Read the `/AcroForm /DR` default resources (§12.7.2, Table 218).
    ///
    /// Returns `/DR /Font` aliases (name, direct or indirect object id,
    /// `/Subtype`, `/BaseFont`, `/Encoding`) and `/DR /ColorSpace` names.
    /// A missing `/AcroForm`, `/DR` or resource category yields an empty
    /// model. Non-dictionary `/DR`, `/Font` or `/ColorSpace` values, empty or
    /// duplicate aliases, non-font `/Font` entries, entries past
    /// [`crate::form_authoring::MAX_FORM_AUTHORING_ENTRIES`] and malformed
    /// entries are refused.
    pub fn form_default_resources(&self) -> Result<FormDefaultResources> {
        let Some(acro) = crate::forms::acro_form(self)? else {
            return Ok(FormDefaultResources::default());
        };
        let Some(value) = acro.get(b"DR") else {
            return Ok(FormDefaultResources::default());
        };
        let categories = resolve_chain(self, value, |object| match object {
            Object::Dictionary(dr) => {
                bounded_count(dr.len(), "/AcroForm /DR entries")?;
                Ok(Some((
                    category_of(dr.get(b"Font"), snapshot_font_category),
                    category_of(dr.get(b"ColorSpace"), snapshot_color_category),
                )))
            }
            Object::Null => Ok(None),
            _ => Err(Error::malformed("/AcroForm /DR must be a dictionary")),
        })?;
        let Some((fonts, color_spaces)) = categories else {
            return Ok(FormDefaultResources::default());
        };
        Ok(FormDefaultResources {
            fonts: font_entries(self, fonts)?,
            color_spaces: color_space_entries(self, color_spaces)?,
        })
    }
}
