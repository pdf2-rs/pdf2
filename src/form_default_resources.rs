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
use crate::form_authoring::MAX_FORM_AUTHORING_ENTRIES;
use crate::object::{Dictionary, Object, ObjectId};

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

fn bounded(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.len() > MAX_FORM_AUTHORING_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_FORM_AUTHORING_ENTRIES,
        });
    }
    Ok(())
}

/// Resolve indirect references until a direct object is reached, bounded so a
/// self-referential chain cannot spin.
pub(crate) fn resolved_object(source: &dyn ObjectSource, value: &Object) -> Result<Object> {
    let mut current = value.clone();
    for _ in 0..32 {
        match current {
            Object::Reference(id) => current = source.get_object(id)?,
            other => return Ok(other),
        }
    }
    Err(Error::malformed("an indirect reference chain is too deep"))
}

fn resource_name(key: &[u8], what: &'static str) -> Result<String> {
    if key.is_empty() {
        return Err(Error::malformed(what));
    }
    crate::caps::bytes(key)
}

fn optional_name(
    source: &dyn ObjectSource,
    dict: &Dictionary,
    key: &[u8],
    message: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolved_object(source, value)? {
        Object::Name(name) => Ok(Some(crate::caps::bytes(&name)?)),
        Object::Null => Ok(None),
        _ => Err(Error::malformed(message)),
    }
}

fn font_encoding(source: &dyn ObjectSource, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"Encoding") else {
        return Ok(None);
    };
    match resolved_object(source, value)? {
        Object::Name(name) => Ok(Some(crate::caps::bytes(&name)?)),
        Object::Dictionary(encoding) => match encoding.get(b"BaseEncoding") {
            Some(value) => match resolved_object(source, value)? {
                Object::Name(name) => Ok(Some(crate::caps::bytes(&name)?)),
                Object::Null => Ok(None),
                _ => Err(Error::malformed(
                    "an /AcroForm /DR /Font /Encoding /BaseEncoding must be a name",
                )),
            },
            None => Ok(None),
        },
        // A Type 0 font may name an encoding CMap stream instead of a name.
        Object::Stream(_) | Object::Null => Ok(None),
        _ => Err(Error::malformed(
            "an /AcroForm /DR /Font /Encoding must be a name or dictionary",
        )),
    }
}

/// Read one `/DR /Font` entry into the public model, refusing entries that do
/// not carry a font dictionary's shape.
pub(crate) fn font_resource(
    source: &dyn ObjectSource,
    alias: String,
    value: &Object,
) -> Result<FormFontResource> {
    let object_id = value.as_reference();
    let dict = match resolved_object(source, value)? {
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "an /AcroForm /DR /Font entry must be a font dictionary",
            ));
        }
    };
    let mut typed = false;
    if let Some(value) = dict.get(b"Type") {
        match resolved_object(source, value)? {
            Object::Name(name) if name == b"Font" => typed = true,
            Object::Null => {}
            _ => {
                return Err(Error::malformed(
                    "an /AcroForm /DR /Font entry must have /Type /Font",
                ));
            }
        }
    }
    let subtype = optional_name(
        source,
        &dict,
        b"Subtype",
        "an /AcroForm /DR /Font /Subtype must be a name",
    )?;
    if !typed && subtype.is_none() {
        return Err(Error::malformed(
            "an /AcroForm /DR /Font entry must be a font dictionary",
        ));
    }
    let base_font = optional_name(
        source,
        &dict,
        b"BaseFont",
        "an /AcroForm /DR /Font /BaseFont must be a name",
    )?;
    let encoding = font_encoding(source, &dict)?;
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

fn font_entries(document: &Document, dr: &Dictionary) -> Result<Vec<FormFontResource>> {
    let Some(value) = dr.get(b"Font") else {
        return Ok(Vec::new());
    };
    let fonts = match resolved_object(document, value)? {
        Object::Dictionary(dict) => dict,
        Object::Null => return Ok(Vec::new()),
        _ => return Err(Error::malformed("/AcroForm /DR /Font must be a dictionary")),
    };
    bounded(&fonts, "/AcroForm /DR /Font entries")?;
    let mut seen: BTreeMap<&[u8], ()> = BTreeMap::new();
    let mut out = Vec::with_capacity(fonts.len());
    for (key, value) in fonts.entries() {
        if seen.insert(key.as_slice(), ()).is_some() {
            return Err(Error::malformed(
                "an /AcroForm /DR /Font alias appears more than once",
            ));
        }
        let alias = resource_name(key, "an /AcroForm /DR /Font alias must not be empty")?;
        out.push(font_resource(document, alias, value)?);
    }
    Ok(out)
}

fn color_space_entries(document: &Document, dr: &Dictionary) -> Result<Vec<String>> {
    let Some(value) = dr.get(b"ColorSpace") else {
        return Ok(Vec::new());
    };
    let color_spaces = match resolved_object(document, value)? {
        Object::Dictionary(dict) => dict,
        Object::Null => return Ok(Vec::new()),
        _ => {
            return Err(Error::malformed(
                "/AcroForm /DR /ColorSpace must be a dictionary",
            ));
        }
    };
    bounded(&color_spaces, "/AcroForm /DR /ColorSpace entries")?;
    let mut seen: BTreeMap<&[u8], ()> = BTreeMap::new();
    let mut out = Vec::with_capacity(color_spaces.len());
    for (key, value) in color_spaces.entries() {
        if seen.insert(key.as_slice(), ()).is_some() {
            return Err(Error::malformed(
                "an /AcroForm /DR /ColorSpace name appears more than once",
            ));
        }
        let name = resource_name(key, "an /AcroForm /DR /ColorSpace name must not be empty")?;
        match resolved_object(document, value)? {
            Object::Name(_) | Object::Array(_) | Object::Dictionary(_) | Object::Stream(_) => {}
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
        let dr = match resolved_object(self, value)? {
            Object::Dictionary(dict) => dict,
            Object::Null => return Ok(FormDefaultResources::default()),
            _ => return Err(Error::malformed("/AcroForm /DR must be a dictionary")),
        };
        bounded(&dr, "/AcroForm /DR entries")?;
        Ok(FormDefaultResources {
            fonts: font_entries(self, &dr)?,
            color_spaces: color_space_entries(self, &dr)?,
        })
    }
}
