//! Shading dictionary reading and authoring-payload validation (§8.7.4
//! Table 77).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_default_colorspaces::validate_default_color_space;
use crate::page_shading_function::{
    exact_numbers, number_array, read_shading_function, shading_resolve, validate_function_value,
};
use crate::page_shading_resources::{
    MAX_BACKGROUND_COMPONENTS, MAX_SHADING_ENTRIES, MAX_VERTICES_PER_ROW, ShadingResourceDetail,
    ShadingResourceEntries,
};

fn optional_number_array<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Vec<f64>>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    if shading_resolve(source, value)?.is_none() {
        return Ok(None);
    }
    Ok(Some(number_array(source, value, what)?))
}

fn bits_entry<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<u32>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match shading_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Integer(bits)) if (1..=32).contains(&bits) => Ok(Some(bits as u32)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn validate_domain_for_type(shading_type: u8, domain: &[f64]) -> Result<()> {
    let ok = match shading_type {
        1 => domain.len() == 4,
        2 | 3 => domain.len() == 2,
        _ => domain.len() >= 2 && domain.len() % 2 == 0,
    };
    if ok {
        Ok(())
    } else {
        Err(Error::malformed(
            "a shading /Domain must be an array of four values for type 1, two for types 2 and 3, or pairs for mesh types",
        ))
    }
}

fn validate_coords_for_type(shading_type: u8, coords: &[f64]) -> Result<()> {
    let ok = match shading_type {
        2 => coords.len() == 4,
        3 => coords.len() == 6,
        _ => coords.len() >= 2 && coords.len() % 2 == 0,
    };
    if ok {
        Ok(())
    } else {
        Err(Error::malformed(
            "a shading /Coords must be an array of four values for type 2 or six for type 3",
        ))
    }
}

fn finite_values(values: &[f64], what: &'static str) -> Result<()> {
    if values.iter().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(Error::malformed(what))
    }
}

/// Check every field of a shading entry payload before authoring.
pub(crate) fn validate_shading_resource_entries<S: ObjectSource + ?Sized>(
    source: &S,
    entries: &ShadingResourceEntries,
) -> Result<()> {
    let shading_type = entries.shading_type.ok_or_else(|| {
        Error::malformed("a shading resource must specify /ShadingType from 1 to 7")
    })?;
    if !(1..=7).contains(&shading_type) {
        return Err(Error::malformed(
            "a shading resource /ShadingType must be an integer from 1 to 7",
        ));
    }
    let color_space = entries
        .color_space
        .as_ref()
        .ok_or_else(|| Error::malformed("a shading resource must specify a /ColorSpace"))?;
    validate_default_color_space(color_space)?;
    if let Some(background) = &entries.background {
        if background.is_empty() || background.len() > MAX_BACKGROUND_COMPONENTS {
            return Err(Error::malformed(
                "a shading /Background must hold 1 to 32 colour components",
            ));
        }
        finite_values(
            background,
            "a shading /Background must hold finite colour components",
        )?;
    }
    if let Some(bbox) = &entries.bbox {
        finite_values(bbox, "a shading /BBox must hold four finite numbers")?;
    }
    if let Some(domain) = &entries.domain {
        finite_values(domain, "a shading /Domain must hold finite numbers")?;
        validate_domain_for_type(shading_type, domain)?;
    }
    if let Some(matrix) = &entries.matrix {
        finite_values(matrix, "a shading /Matrix must hold six finite numbers")?;
    }
    if let Some(coords) = &entries.coords {
        finite_values(coords, "a shading /Coords must hold finite numbers")?;
        validate_coords_for_type(shading_type, coords)?;
    }
    if let Some(function) = &entries.function {
        validate_function_value(source, function)?;
    }
    for (value, what) in [
        (
            entries.bits_per_coordinate,
            "a shading /BitsPerCoordinate must be an integer from 1 to 32",
        ),
        (
            entries.bits_per_component,
            "a shading /BitsPerComponent must be an integer from 1 to 32",
        ),
        (
            entries.bits_per_flag,
            "a shading /BitsPerFlag must be an integer from 1 to 32",
        ),
    ] {
        if let Some(bits) = value
            && !(1..=32).contains(&bits)
        {
            return Err(Error::malformed(what));
        }
    }
    if let Some(vertices) = entries.vertices_per_row
        && !(2..=MAX_VERTICES_PER_ROW).contains(&vertices)
    {
        return Err(Error::malformed(
            "a shading /VerticesPerRow must be an integer from 2 to 32769",
        ));
    }
    if let Some(decode) = &entries.decode {
        finite_values(decode, "a shading /Decode must hold finite numbers")?;
    }
    if matches!(shading_type, 1..=3) && entries.function.is_none() {
        return Err(Error::malformed(
            "a shading of type 1, 2 or 3 must specify a /Function",
        ));
    }
    if matches!(shading_type, 2 | 3) && entries.coords.is_none() {
        return Err(Error::malformed(
            "a shading of type 2 or 3 must specify /Coords",
        ));
    }
    if shading_type == 5 && entries.vertices_per_row.is_none() {
        return Err(Error::malformed(
            "a type 5 shading must specify /VerticesPerRow",
        ));
    }
    if matches!(shading_type, 4..=7) && entries.bits_per_coordinate.is_none() {
        return Err(Error::malformed(
            "a mesh shading must specify /BitsPerCoordinate",
        ));
    }
    if matches!(shading_type, 4..=7) && entries.bits_per_component.is_none() {
        return Err(Error::malformed(
            "a mesh shading must specify /BitsPerComponent",
        ));
    }
    if matches!(shading_type, 4..=7) && entries.decode.is_none() {
        return Err(Error::malformed("a mesh shading must specify /Decode"));
    }
    if matches!(shading_type, 4 | 6 | 7) && entries.bits_per_flag.is_none() {
        return Err(Error::malformed(
            "a type 4, 6 or 7 shading must specify /BitsPerFlag",
        ));
    }
    Ok(())
}

/// Read and validate one shading dictionary's entries.
pub(crate) fn read_shading_dict<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<ShadingResourceDetail> {
    if dict.entries().len() > MAX_SHADING_ENTRIES {
        return Err(Error::TooMany {
            what: "a shading dictionary's entries",
            limit: MAX_SHADING_ENTRIES,
        });
    }
    let shading_type = match dict.get(b"ShadingType") {
        Some(value) => match shading_resolve(source, value)? {
            Some(Object::Integer(kind)) if (1..=7).contains(&kind) => kind as u8,
            _ => {
                return Err(Error::malformed(
                    "a shading /ShadingType must be an integer from 1 to 7",
                ));
            }
        },
        None => return Err(Error::malformed("a shading without /ShadingType")),
    };
    let color_space = match dict.get(b"ColorSpace") {
        Some(value) => shading_resolve(source, value)?
            .ok_or_else(|| Error::malformed("a shading without a /ColorSpace"))?,
        None => return Err(Error::malformed("a shading without a /ColorSpace")),
    };
    validate_default_color_space(&color_space)?;
    let background = match optional_number_array(
        source,
        dict,
        b"Background",
        "a shading /Background must be an array of finite numbers",
    )? {
        Some(values) => {
            if values.is_empty() || values.len() > MAX_BACKGROUND_COMPONENTS {
                return Err(Error::malformed(
                    "a shading /Background must hold 1 to 32 colour components",
                ));
            }
            Some(values)
        }
        None => None,
    };
    let bbox = match dict.get(b"BBox") {
        Some(value) if shading_resolve(source, value)?.is_some() => Some(exact_numbers::<_, 4>(
            source,
            value,
            "a shading /BBox must be an array of four finite numbers",
        )?),
        _ => None,
    };
    let anti_alias = match dict.get(b"AntiAlias") {
        None => None,
        Some(value) => match shading_resolve(source, value)? {
            None => None,
            Some(Object::Boolean(flag)) => Some(flag),
            Some(_) => {
                return Err(Error::malformed(
                    "a shading /AntiAlias entry must be a boolean",
                ));
            }
        },
    };
    let domain = match optional_number_array(
        source,
        dict,
        b"Domain",
        "a shading /Domain must be an array of finite numbers",
    )? {
        Some(values) => {
            validate_domain_for_type(shading_type, &values)?;
            Some(values)
        }
        None => None,
    };
    let matrix = match dict.get(b"Matrix") {
        Some(value) if shading_resolve(source, value)?.is_some() => Some(exact_numbers::<_, 6>(
            source,
            value,
            "a shading /Matrix must be an array of six finite numbers",
        )?),
        _ => None,
    };
    let function = match dict.get(b"Function") {
        None => None,
        Some(value) => match shading_resolve(source, value)? {
            None => None,
            Some(_) => Some(read_shading_function(source, value)?),
        },
    };
    let extend = match dict.get(b"Extend") {
        Some(value) => match shading_resolve(source, value)? {
            None => None,
            Some(resolved) => {
                let Object::Array(items) = resolved else {
                    return Err(Error::malformed(
                        "a shading /Extend must be an array of two booleans",
                    ));
                };
                if items.len() != 2 {
                    return Err(Error::malformed(
                        "a shading /Extend must be an array of two booleans",
                    ));
                }
                let mut flags = [false; 2];
                for (index, item) in items.iter().enumerate() {
                    flags[index] = match shading_resolve(source, item)? {
                        Some(Object::Boolean(flag)) => flag,
                        _ => {
                            return Err(Error::malformed(
                                "a shading /Extend must be an array of two booleans",
                            ));
                        }
                    };
                }
                Some(flags)
            }
        },
        None => None,
    };
    let coords = match optional_number_array(
        source,
        dict,
        b"Coords",
        "a shading /Coords must be an array of finite numbers",
    )? {
        Some(values) => {
            validate_coords_for_type(shading_type, &values)?;
            Some(values)
        }
        None => None,
    };
    let bits_per_coordinate = bits_entry(
        source,
        dict,
        b"BitsPerCoordinate",
        "a shading /BitsPerCoordinate must be an integer from 1 to 32",
    )?;
    let bits_per_component = bits_entry(
        source,
        dict,
        b"BitsPerComponent",
        "a shading /BitsPerComponent must be an integer from 1 to 32",
    )?;
    let bits_per_flag = bits_entry(
        source,
        dict,
        b"BitsPerFlag",
        "a shading /BitsPerFlag must be an integer from 1 to 32",
    )?;
    let decode = optional_number_array(
        source,
        dict,
        b"Decode",
        "a shading /Decode must be an array of finite numbers",
    )?;
    let vertices_per_row = match dict.get(b"VerticesPerRow") {
        None => None,
        Some(value) => match shading_resolve(source, value)? {
            None => None,
            Some(Object::Integer(vertices))
                if (2..=MAX_VERTICES_PER_ROW as i64).contains(&vertices) =>
            {
                Some(vertices as u32)
            }
            Some(_) => {
                return Err(Error::malformed(
                    "a shading /VerticesPerRow must be an integer from 2 to 32769",
                ));
            }
        },
    };
    if matches!(shading_type, 1..=3) && function.is_none() {
        return Err(Error::malformed(
            "a shading of type 1, 2 or 3 must have a /Function",
        ));
    }
    if matches!(shading_type, 2 | 3) && coords.is_none() {
        return Err(Error::malformed(
            "a shading of type 2 or 3 must have /Coords",
        ));
    }
    if shading_type == 5 && vertices_per_row.is_none() {
        return Err(Error::malformed(
            "a type 5 shading must have /VerticesPerRow",
        ));
    }
    if matches!(shading_type, 4..=7) && bits_per_coordinate.is_none() {
        return Err(Error::malformed(
            "a mesh shading must have /BitsPerCoordinate",
        ));
    }
    if matches!(shading_type, 4..=7) && bits_per_component.is_none() {
        return Err(Error::malformed(
            "a mesh shading must have /BitsPerComponent",
        ));
    }
    if matches!(shading_type, 4..=7) && decode.is_none() {
        return Err(Error::malformed("a mesh shading must have /Decode"));
    }
    if matches!(shading_type, 4 | 6 | 7) && bits_per_flag.is_none() {
        return Err(Error::malformed(
            "a type 4, 6 or 7 shading must have /BitsPerFlag",
        ));
    }
    Ok(ShadingResourceDetail {
        name: String::new(),
        object: None,
        shading_type,
        color_space,
        background,
        bbox,
        anti_alias,
        domain,
        matrix,
        function,
        extend,
        coords,
        bits_per_coordinate,
        bits_per_component,
        bits_per_flag,
        decode,
        vertices_per_row,
    })
}
