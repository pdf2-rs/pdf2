//! Colour-space resource family parsers (§8.6.5 Tables 63–70).

use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_default_colorspaces::{
    MAX_COLOR_SPACE_ENTRIES, resolve_chain, validate_default_color_space,
};

/// Most colourants a `/DeviceN` colour space may name.
const MAX_DEVICEN_COMPONENTS: usize = 32;

use super::read::{
    Inspected, check_resolved, colour_space_object, integer, is_function, is_lookup, name_text,
    number, number_array, optional_dict, optional_gamma, optional_gamma_triple, optional_name,
    resolve_inspected,
};
use super::{
    CalGrayColorSpace, CalRgbColorSpace, DeviceNAttributes, DeviceNColorSpace, IccBasedColorSpace,
    IndexedColorSpace, LabColorSpace, PageColorSpaceDetails, PatternColorSpace,
    SeparationColorSpace,
};

pub(super) fn parse_cal_gray<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() != 2 {
        return Err(Error::malformed(
            "a /CalGray colour space must have two entries",
        ));
    }
    let dict = match resolve_inspected(source, &items[1])? {
        Inspected::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "a /CalGray colour space must carry a dictionary",
            ));
        }
    };
    Ok(PageColorSpaceDetails::CalGray(CalGrayColorSpace {
        white_point: number_array::<3, S>(
            source,
            &dict,
            b"WhitePoint",
            "a /CalGray /WhitePoint must be an array of three numbers",
        )?,
        black_point: number_array::<3, S>(
            source,
            &dict,
            b"BlackPoint",
            "a /CalGray /BlackPoint must be an array of three numbers",
        )?,
        gamma: optional_gamma(source, &dict, "a /CalGray /Gamma must be a positive number")?,
    }))
}

pub(super) fn parse_cal_rgb<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() != 2 {
        return Err(Error::malformed(
            "a /CalRGB colour space must have two entries",
        ));
    }
    let dict = match resolve_inspected(source, &items[1])? {
        Inspected::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "a /CalRGB colour space must carry a dictionary",
            ));
        }
    };
    Ok(PageColorSpaceDetails::CalRgb(CalRgbColorSpace {
        white_point: number_array::<3, S>(
            source,
            &dict,
            b"WhitePoint",
            "a /CalRGB /WhitePoint must be an array of three numbers",
        )?,
        black_point: number_array::<3, S>(
            source,
            &dict,
            b"BlackPoint",
            "a /CalRGB /BlackPoint must be an array of three numbers",
        )?,
        gamma: optional_gamma_triple(
            source,
            &dict,
            "a /CalRGB /Gamma must be an array of three positive numbers",
        )?,
        matrix: number_array::<9, S>(
            source,
            &dict,
            b"Matrix",
            "a /CalRGB /Matrix must be an array of nine numbers",
        )?,
    }))
}

pub(super) fn parse_lab<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() != 2 {
        return Err(Error::malformed(
            "a /Lab colour space must have two entries",
        ));
    }
    let dict = match resolve_inspected(source, &items[1])? {
        Inspected::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "a /Lab colour space must carry a dictionary",
            ));
        }
    };
    Ok(PageColorSpaceDetails::Lab(LabColorSpace {
        white_point: number_array::<3, S>(
            source,
            &dict,
            b"WhitePoint",
            "a /Lab /WhitePoint must be an array of three numbers",
        )?,
        black_point: number_array::<3, S>(
            source,
            &dict,
            b"BlackPoint",
            "a /Lab /BlackPoint must be an array of three numbers",
        )?,
        range: number_array::<4, S>(
            source,
            &dict,
            b"Range",
            "a /Lab /Range must be an array of four numbers",
        )?,
    }))
}

pub(super) fn parse_icc_based<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() != 2 {
        return Err(Error::malformed(
            "an /ICCBased colour space must have two entries",
        ));
    }
    let dict = match resolve_inspected(source, &items[1])? {
        Inspected::Stream(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "an /ICCBased colour space must reference a profile stream",
            ));
        }
    };
    if dict.entries().len() > MAX_COLOR_SPACE_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ICCBased profile stream dictionary's entries",
            limit: MAX_COLOR_SPACE_ENTRIES,
        });
    }
    let n_value = dict
        .get(b"N")
        .ok_or_else(|| Error::malformed("an /ICCBased profile stream must carry /N"))?;
    let n = integer(
        source,
        n_value,
        "an /ICCBased /N must be the integer 1, 3 or 4",
    )?;
    let components = match n {
        1 | 3 | 4 => n as u8,
        _ => return Err(Error::malformed("an /ICCBased /N must be 1, 3 or 4")),
    };
    let alternate = match dict.get(b"Alternate") {
        None => None,
        Some(value) => match resolve_chain(source, value, "an /ICCBased /Alternate is too deep")? {
            None => None,
            Some(object) => {
                validate_default_color_space(&object)?;
                Some(object)
            }
        },
    };
    let range = match dict.get(b"Range") {
        None => None,
        Some(value) => match resolve_inspected(source, value)? {
            Inspected::Null => None,
            Inspected::Array(items) => {
                let expected = usize::from(components) * 2;
                if items.len() != expected {
                    return Err(Error::malformed(
                        "an /ICCBased /Range must hold two numbers per component",
                    ));
                }
                let what = "an /ICCBased /Range component must be a finite number";
                let mut out = Vec::with_capacity(items.len());
                for item in &items {
                    out.push(number(source, item, what)?);
                }
                Some(out)
            }
            _ => {
                return Err(Error::malformed(
                    "an /ICCBased /Range must be an array of numbers",
                ));
            }
        },
    };
    Ok(PageColorSpaceDetails::IccBased(IccBasedColorSpace {
        components,
        alternate,
        range,
        metadata: metadata_ref(source, &dict)?,
    }))
}

fn metadata_ref<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(b"Metadata") else {
        return Ok(None);
    };
    check_resolved(
        source,
        value,
        |inspected| matches!(inspected, Inspected::Stream(_)),
        "an /ICCBased /Metadata entry must reference a metadata stream",
    )?;
    Ok(value.as_reference())
}

pub(super) fn parse_indexed<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() != 4 {
        return Err(Error::malformed(
            "an /Indexed colour space must have four entries",
        ));
    }
    let base = colour_space_object(source, &items[1], "an /Indexed base must be a colour space")?;
    let hival = integer(
        source,
        &items[2],
        "an /Indexed /hival must be an integer between 0 and 255",
    )?;
    if !(0..=255).contains(&hival) {
        return Err(Error::malformed(
            "an /Indexed /hival must be between 0 and 255",
        ));
    }
    check_resolved(
        source,
        &items[3],
        is_lookup,
        "an /Indexed lookup must be a string or a stream",
    )?;
    Ok(PageColorSpaceDetails::Indexed(IndexedColorSpace {
        base,
        hival,
        lookup: items[3].clone(),
    }))
}

pub(super) fn parse_separation<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() != 4 {
        return Err(Error::malformed(
            "a /Separation colour space must have four entries",
        ));
    }
    let colorant = name_text(
        source,
        &items[1],
        "a /Separation colorant must be a non-empty name",
    )?;
    let alternate = colour_space_object(
        source,
        &items[2],
        "a /Separation alternate must be a colour space",
    )?;
    check_resolved(
        source,
        &items[3],
        is_function,
        "a /Separation tint transform must be a function dictionary or stream",
    )?;
    Ok(PageColorSpaceDetails::Separation(SeparationColorSpace {
        colorant,
        alternate,
        tint_transform: items[3].clone(),
    }))
}

pub(super) fn parse_device_n<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() != 4 && items.len() != 5 {
        return Err(Error::malformed(
            "a /DeviceN colour space must have four or five entries",
        ));
    }
    let names_items = match resolve_inspected(source, &items[1])? {
        Inspected::Array(names) => names,
        _ => {
            return Err(Error::malformed(
                "a /DeviceN colour space must carry an array of colorant names",
            ));
        }
    };
    if names_items.is_empty() {
        return Err(Error::malformed(
            "a /DeviceN colour space must name at least one colorant",
        ));
    }
    if names_items.len() > MAX_DEVICEN_COMPONENTS {
        return Err(Error::TooMany {
            what: "a /DeviceN colourant array",
            limit: MAX_DEVICEN_COMPONENTS,
        });
    }
    let mut names = Vec::with_capacity(names_items.len());
    for item in &names_items {
        names.push(name_text(
            source,
            item,
            "a /DeviceN colorant must be a non-empty name",
        )?);
    }
    let alternate = colour_space_object(
        source,
        &items[2],
        "a /DeviceN alternate must be a colour space",
    )?;
    check_resolved(
        source,
        &items[3],
        is_function,
        "a /DeviceN tint transform must be a function dictionary or stream",
    )?;
    let attributes = match items.get(4) {
        None => None,
        Some(value) => match resolve_inspected(source, value)? {
            Inspected::Null => None,
            Inspected::Dictionary(dict) => Some(parse_device_n_attributes(source, dict)?),
            _ => {
                return Err(Error::malformed(
                    "a /DeviceN attributes entry must be a dictionary",
                ));
            }
        },
    };
    Ok(PageColorSpaceDetails::DeviceN(DeviceNColorSpace {
        names,
        alternate,
        tint_transform: items[3].clone(),
        attributes,
    }))
}

pub(super) fn parse_device_n_attributes<S: ObjectSource + ?Sized>(
    source: &S,
    dict: Dictionary,
) -> Result<DeviceNAttributes> {
    if dict.entries().len() > MAX_COLOR_SPACE_ENTRIES {
        return Err(Error::TooMany {
            what: "a /DeviceN attributes dictionary's entries",
            limit: MAX_COLOR_SPACE_ENTRIES,
        });
    }
    Ok(DeviceNAttributes {
        subtype: optional_name(
            source,
            &dict,
            b"Subtype",
            "a /DeviceN /Attributes /Subtype must be a non-empty name",
        )?,
        colorants: optional_dict(
            source,
            &dict,
            b"Colorants",
            "a /DeviceN /Attributes /Colorants must be a dictionary",
        )?,
        process: optional_dict(
            source,
            &dict,
            b"Process",
            "a /DeviceN /Attributes /Process must be a dictionary",
        )?,
    })
}

pub(super) fn parse_pattern<S: ObjectSource + ?Sized>(
    source: &S,
    items: &[Object],
) -> Result<PageColorSpaceDetails> {
    if items.len() > 2 {
        return Err(Error::malformed(
            "a /Pattern colour space must have one or two entries",
        ));
    }
    let base = match items.get(1) {
        None => None,
        Some(value) => Some(colour_space_object(
            source,
            value,
            "a /Pattern base must be a colour space",
        )?),
    };
    Ok(PageColorSpaceDetails::Pattern(PatternColorSpace { base }))
}
