//! Page prepress entries `/BoxColorInfo` and `/SeparationInfo` (§14.11.2.2
//! Table 396, §14.11.4 Table 400).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

mod read;

/// Most entries in a prepress dictionary or array.
const MAX_PREPRESS_ENTRIES: usize = 4096;
/// Most colourants a `/DeviceN` colour space may name.
const MAX_DEVICEN_COLOURANTS: usize = 32;
/// Longest prepress name or text string.
const MAX_PREPRESS_TEXT_BYTES: usize = 4096;

/// How a page box guideline is drawn (Table 397).
#[derive(Debug, Clone, PartialEq)]
pub struct BoxStyle {
    /// `/C` DeviceRGB colour components, each in `0.0..=1.0`; default
    /// `[0.0, 0.0, 0.0]`.
    pub color: [f64; 3],
    /// `/W` guideline width in default user space units; default `1.0`.
    pub width: f64,
    /// `/S` guideline style name, such as `S` solid or `D` dashed; default
    /// `S`.
    pub style: String,
    /// `/D` dash array in default user space units; default `[3.0]`.
    pub dash: Vec<f64>,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            color: [0.0, 0.0, 0.0],
            width: 1.0,
            style: String::from("S"),
            dash: vec![3.0],
        }
    }
}

/// A page's `/BoxColorInfo` dictionary (Table 396): guideline styles for the
/// page boundaries, each absent when the page names no style for that box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoxColorInfo {
    /// `/MediaBox` guideline style, when present.
    pub media_box: Option<BoxStyle>,
    /// `/CropBox` guideline style, when present.
    pub crop_box: Option<BoxStyle>,
    /// `/BleedBox` guideline style, when present.
    pub bleed_box: Option<BoxStyle>,
    /// `/TrimBox` guideline style, when present.
    pub trim_box: Option<BoxStyle>,
    /// `/ArtBox` guideline style, when present.
    pub art_box: Option<BoxStyle>,
}

/// A page's `/SeparationInfo` dictionary (Table 400): the colorant and related
/// pages of a separation in a preseparated document.
#[derive(Debug, Clone, PartialEq)]
pub struct SeparationInfo {
    /// `/Pages` zero-based indices of the pages that are separations of the
    /// same document page.
    pub pages: Vec<usize>,
    /// `/DeviceColorant` device colorant name or text string, such as `Cyan`.
    pub device_colorant: String,
    /// `/ColorSpace` Separation or DeviceN colour space array, preserved as
    /// written, or `None` when absent.
    pub color_space: Option<Vec<Object>>,
}

fn number_object(value: f64) -> Object {
    if value % 1.0 == 0.0 && value >= i64::MIN as f64 && value < i64::MAX as f64 {
        Object::Integer(value as i64)
    } else {
        Object::Real(value)
    }
}

fn resolve_shallow<F>(resolve: &F, object: &Object) -> Result<Object>
where
    F: Fn(&Object) -> Result<Object>,
{
    resolve(object)
}

fn validate_box_style(style: &BoxStyle) -> Result<()> {
    for component in style.color {
        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
            return Err(Error::malformed(
                "a box style /C component must be finite and between 0 and 1",
            ));
        }
    }
    if !style.width.is_finite() || style.width < 0.0 {
        return Err(Error::malformed(
            "a box style /W width must be finite and non-negative",
        ));
    }
    if style.style.is_empty() || style.style.len() > MAX_PREPRESS_TEXT_BYTES {
        return Err(Error::malformed(
            "a box style /S name must be non-empty and at most 4096 bytes",
        ));
    }
    if style
        .style
        .as_bytes()
        .iter()
        .any(|byte| *byte == 0 || *byte == b'/' || *byte == b'#')
    {
        return Err(Error::malformed("a box style /S name is malformed"));
    }
    if style.dash.len() > MAX_PREPRESS_ENTRIES {
        return Err(Error::TooMany {
            what: "a box style /D dash array",
            limit: MAX_PREPRESS_ENTRIES,
        });
    }
    for value in &style.dash {
        if !value.is_finite() || *value < 0.0 {
            return Err(Error::malformed(
                "a box style /D dash entry must be finite and non-negative",
            ));
        }
    }
    Ok(())
}

fn box_style_dictionary(style: &BoxStyle) -> Result<Dictionary> {
    validate_box_style(style)?;
    let mut dict = Dictionary::new();
    dict.insert(
        "C",
        Object::Array(style.color.into_iter().map(number_object).collect()),
    );
    dict.insert("W", number_object(style.width));
    dict.insert("S", Object::name(style.style.as_str()));
    dict.insert(
        "D",
        Object::Array(style.dash.iter().copied().map(number_object).collect()),
    );
    Ok(dict)
}

/// Build a `/BoxColorInfo` dictionary, validating every style before the
/// caller mutates the page.
pub(crate) fn box_color_dictionary(info: &BoxColorInfo) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    let entries = [
        ("MediaBox", &info.media_box),
        ("CropBox", &info.crop_box),
        ("BleedBox", &info.bleed_box),
        ("TrimBox", &info.trim_box),
        ("ArtBox", &info.art_box),
    ];
    for (key, style) in entries {
        if let Some(style) = style {
            dict.insert(key, Object::Dictionary(box_style_dictionary(style)?));
        }
    }
    Ok(dict)
}

fn validate_colorant_name<F>(name: &Object, resolve: &F) -> Result<()>
where
    F: Fn(&Object) -> Result<Object>,
{
    match resolve_shallow(resolve, name)? {
        Object::Name(bytes) => {
            if bytes.is_empty() || bytes.len() > MAX_PREPRESS_TEXT_BYTES {
                return Err(Error::malformed(
                    "a colour space colorant name must be non-empty and at most 4096 bytes",
                ));
            }
            Ok(())
        }
        _ => Err(Error::malformed("a colour space colorant must be a name")),
    }
}

fn validate_alternate_space<F>(name: &Object, resolve: &F) -> Result<()>
where
    F: Fn(&Object) -> Result<Object>,
{
    match resolve_shallow(resolve, name)? {
        Object::Name(bytes) => {
            if bytes.is_empty() || bytes.len() > MAX_PREPRESS_TEXT_BYTES {
                return Err(Error::malformed(
                    "an alternate colour space name must be non-empty and at most 4096 bytes",
                ));
            }
            Ok(())
        }
        Object::Array(items) => {
            if items.len() < 2 || items.len() > MAX_PREPRESS_ENTRIES {
                return Err(Error::malformed(
                    "an alternate colour space array has the wrong length",
                ));
            }
            Ok(())
        }
        _ => Err(Error::malformed(
            "an alternate colour space must be a name or an array",
        )),
    }
}

fn validate_color_space<F>(items: &[Object], resolve: F) -> Result<()>
where
    F: Fn(&Object) -> Result<Object>,
{
    if items.len() != 4 && items.len() != 5 {
        return Err(Error::malformed(
            "a separation /ColorSpace must have four or five entries",
        ));
    }
    let family = match resolve_shallow(&resolve, &items[0])? {
        Object::Name(name) => name,
        _ => {
            return Err(Error::malformed(
                "a separation /ColorSpace must be a /Separation or /DeviceN array",
            ));
        }
    };
    match family.as_slice() {
        b"Separation" => {
            if items.len() != 4 {
                return Err(Error::malformed(
                    "a /Separation colour space must have four entries",
                ));
            }
            validate_colorant_name(&items[1], &resolve)?;
        }
        b"DeviceN" => {
            let names = match resolve_shallow(&resolve, &items[1])? {
                Object::Array(names) => names,
                _ => {
                    return Err(Error::malformed(
                        "a /DeviceN colour space must carry an array of colorant names",
                    ));
                }
            };
            if names.is_empty() {
                return Err(Error::malformed(
                    "a /DeviceN colour space must name at least one colorant",
                ));
            }
            if names.len() > MAX_DEVICEN_COLOURANTS {
                return Err(Error::TooMany {
                    what: "a /DeviceN colourant array",
                    limit: MAX_DEVICEN_COLOURANTS,
                });
            }
            for name in &names {
                validate_colorant_name(name, &resolve)?;
            }
        }
        _ => {
            return Err(Error::malformed(
                "a separation /ColorSpace must be a /Separation or /DeviceN array",
            ));
        }
    }
    validate_alternate_space(&items[2], &resolve)?;
    match resolve_shallow(&resolve, &items[3])? {
        Object::Dictionary(_) | Object::Stream(_) => {}
        _ => {
            return Err(Error::malformed(
                "a colour space tint transform must be a function dictionary or stream",
            ));
        }
    }
    if items.len() == 5 {
        match resolve_shallow(&resolve, &items[4])? {
            Object::Dictionary(_) | Object::Null => {}
            _ => {
                return Err(Error::malformed(
                    "a /DeviceN colour space attributes entry must be a dictionary",
                ));
            }
        }
    }
    Ok(())
}

/// Build a `/SeparationInfo` dictionary for pages with `page_ids`, validating
/// the colorant, colour space and every `/Pages` reference before mutation.
pub(crate) fn separation_dictionary(
    info: &SeparationInfo,
    page_ids: &[Option<ObjectId>],
) -> Result<Dictionary> {
    if info.pages.is_empty() {
        return Err(Error::malformed(
            "a separation /Pages array must not be empty",
        ));
    }
    if info.pages.len() > MAX_PREPRESS_ENTRIES {
        return Err(Error::TooMany {
            what: "a separation /Pages array",
            limit: MAX_PREPRESS_ENTRIES,
        });
    }
    if info.device_colorant.is_empty() {
        return Err(Error::malformed(
            "a separation /DeviceColorant must not be empty",
        ));
    }
    if info.device_colorant.len() > MAX_PREPRESS_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a separation /DeviceColorant",
            limit: MAX_PREPRESS_TEXT_BYTES,
        });
    }
    let mut pages = Vec::with_capacity(info.pages.len());
    for index in &info.pages {
        let Some(slot) = page_ids.get(*index) else {
            return Err(Error::malformed(
                "a separation /Pages index is past the last page",
            ));
        };
        let Some(id) = slot else {
            return Err(Error::malformed(
                "a separation /Pages entry references a direct page",
            ));
        };
        pages.push(Object::Reference(*id));
    }
    let mut dict = Dictionary::new();
    dict.insert("Pages", Object::Array(pages));
    dict.insert(
        "DeviceColorant",
        Object::Name(info.device_colorant.as_bytes().to_vec()),
    );
    if let Some(items) = &info.color_space {
        validate_color_space(items, |object| Ok(object.clone()))?;
        dict.insert("ColorSpace", Object::Array(items.clone()));
    }
    Ok(dict)
}

/// The indirect id of every page in order, with `None` where a page is direct.
pub(crate) fn page_ids_without_direct(
    edit: &crate::edit::MutableDocument,
) -> Result<Vec<Option<ObjectId>>> {
    Ok(edit.pages()?.into_iter().map(|page| page.id).collect())
}
