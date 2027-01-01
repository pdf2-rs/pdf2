//! Field parsing for [`super::Document::page_xobject_details`].

use alloc::string::String;

use crate::caps;
use crate::date::PdfDate;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;
use crate::page_form_xobject_ref::{FormXObjectReference, parse_reference_fields};
use crate::page_group::PageGroup;
use crate::page_inventory::{check_entries, resolve};

use super::{FormXObjectDetail, FormXObjectResources, PostScriptXObjectDetail};

/// The identity matrix used when a Form XObject has no `/Matrix`.
const IDENTITY_MATRIX: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Resolve an entry of `dict`, treating `null` as absent.
fn field(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<Object>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

/// An optional `/Type`-style name entry, bounded by the text cap.
fn optional_name(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    match field(document, dict, key)? {
        None => Ok(None),
        Some(Object::Name(name)) => Ok(Some(caps::bytes(&name)?)),
        Some(_) => Err(Error::malformed(what)),
    }
}

/// A non-negative integer entry, treating `null` as absent.
fn non_negative_int(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<i64>> {
    match field(document, dict, key)? {
        None => Ok(None),
        Some(Object::Integer(number)) if number >= 0 => Ok(Some(number)),
        Some(_) => Err(Error::malformed(what)),
    }
}

/// One finite number of an array entry, with indirect entries resolved.
fn finite_number(document: &Document, item: &Object, what: &'static str) -> Result<f64> {
    match resolve(document, item)? {
        Object::Integer(number) => Ok(number as f64),
        Object::Real(number) if number.is_finite() => Ok(number),
        _ => Err(Error::malformed(what)),
    }
}

/// Parse the `/BBox` array of a Form XObject dictionary.
fn bbox(document: &Document, dict: &Dictionary) -> Result<Option<Rect>> {
    const WHAT: &str = "a Form XObject /BBox must be an array of four finite numbers";
    let Some(value) = field(document, dict, b"BBox")? else {
        return Ok(None);
    };
    let Object::Array(items) = value else {
        return Err(Error::malformed(WHAT));
    };
    if items.len() != 4 {
        return Err(Error::malformed(WHAT));
    }
    let mut coordinates = [0.0; 4];
    for (slot, item) in coordinates.iter_mut().zip(&items) {
        *slot = finite_number(document, item, WHAT)?;
    }
    Ok(Some(Rect::new(
        coordinates[0],
        coordinates[1],
        coordinates[2],
        coordinates[3],
    )))
}

/// Parse the `/Matrix` array of a Form XObject dictionary, defaulting to the
/// identity.
fn matrix(document: &Document, dict: &Dictionary) -> Result<[f64; 6]> {
    const WHAT: &str = "a Form XObject /Matrix must be an array of six finite numbers";
    let Some(value) = field(document, dict, b"Matrix")? else {
        return Ok(IDENTITY_MATRIX);
    };
    let Object::Array(items) = value else {
        return Err(Error::malformed(WHAT));
    };
    if items.len() != 6 {
        return Err(Error::malformed(WHAT));
    }
    let mut values = [0.0; 6];
    for (slot, item) in values.iter_mut().zip(&items) {
        *slot = finite_number(document, item, WHAT)?;
    }
    Ok(values)
}

/// Summarize a Form XObject's `/Resources` dictionary.
fn resources(document: &Document, dict: &Dictionary) -> Result<Option<FormXObjectResources>> {
    const CATEGORY: &str = "a Form XObject /Resources category must be a dictionary";
    let Some(value) = field(document, dict, b"Resources")? else {
        return Ok(None);
    };
    let Object::Dictionary(bundle) = value else {
        return Err(Error::malformed(
            "a Form XObject /Resources must be a dictionary",
        ));
    };
    check_entries(
        bundle.entries().len(),
        "a Form XObject /Resources dictionary's entries",
    )?;
    let count = |key: &[u8]| -> Result<usize> {
        match field(document, &bundle, key)? {
            None => Ok(0),
            Some(Object::Dictionary(category)) => {
                check_entries(
                    category.entries().len(),
                    "a Form XObject /Resources category entries",
                )?;
                Ok(category.entries().len())
            }
            Some(_) => Err(Error::malformed(CATEGORY)),
        }
    };
    Ok(Some(FormXObjectResources {
        entries: bundle.entries().len(),
        ext_gstates: count(b"ExtGState")?,
        color_spaces: count(b"ColorSpace")?,
        patterns: count(b"Pattern")?,
        shadings: count(b"Shading")?,
        xobjects: count(b"XObject")?,
        fonts: count(b"Font")?,
        properties: count(b"Properties")?,
    }))
}

/// Parse a Form XObject's `/Group` transparency group dictionary.
fn group(document: &Document, dict: &Dictionary) -> Result<Option<PageGroup>> {
    let Some(value) = field(document, dict, b"Group")? else {
        return Ok(None);
    };
    let Object::Dictionary(group) = value else {
        return Err(Error::malformed(
            "a Form XObject /Group must be a dictionary",
        ));
    };
    check_entries(
        group.entries().len(),
        "a Form XObject /Group dictionary's entries",
    )?;
    match group.get(b"S") {
        Some(value) => match resolve(document, value)? {
            Object::Name(name) if name.as_slice() == b"Transparency" => {}
            _ => {
                return Err(Error::malformed(
                    "a Form XObject /Group /S must be /Transparency",
                ));
            }
        },
        None => {
            return Err(Error::malformed("a Form XObject /Group is missing /S"));
        }
    }
    let color_space = match field(document, &group, b"CS")? {
        None => None,
        Some(Object::Name(name)) => {
            if name.is_empty() {
                return Err(Error::malformed(
                    "a Form XObject /Group /CS name must not be empty",
                ));
            }
            Some(caps::bytes(&name)?)
        }
        Some(_) => {
            return Err(Error::malformed("a Form XObject /Group /CS must be a name"));
        }
    };
    let flag = |key: &[u8]| -> Result<bool> {
        match field(document, &group, key)? {
            None => Ok(false),
            Some(Object::Boolean(flag)) => Ok(flag),
            Some(_) => Err(Error::malformed(
                "a Form XObject /Group flags must be boolean",
            )),
        }
    };
    Ok(Some(PageGroup {
        color_space,
        isolated: flag(b"I")?,
        knockout: flag(b"K")?,
    }))
}

/// Parse a Form XObject's `/Ref` reference dictionary.
fn reference(
    document: &Document,
    dict: &Dictionary,
    name: &str,
    object: Option<ObjectId>,
) -> Result<Option<FormXObjectReference>> {
    let Some(value) = field(document, dict, b"Ref")? else {
        return Ok(None);
    };
    let Object::Dictionary(reference) = value else {
        return Err(Error::malformed(
            "a Form XObject /Ref must be a reference dictionary",
        ));
    };
    let fields = parse_reference_fields(document, &reference)?;
    Ok(Some(FormXObjectReference {
        name: String::from(name),
        object,
        file: fields.file,
        page: fields.page,
        id: fields.id,
    }))
}

/// Whether a `/Metadata` entry is present and resolves to a stream.
fn has_metadata(document: &Document, dict: &Dictionary) -> Result<bool> {
    let Some(value) = dict.get(b"Metadata") else {
        return Ok(false);
    };
    match resolve(document, value)? {
        Object::Null => Ok(false),
        Object::Stream(_) => Ok(true),
        _ => Err(Error::malformed(
            "a Form XObject /Metadata must be a stream",
        )),
    }
}

/// Whether a `key` entry is present and resolves to a bounded dictionary.
fn has_dictionary(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
    entries: &'static str,
) -> Result<bool> {
    let Some(value) = dict.get(key) else {
        return Ok(false);
    };
    match resolve(document, value)? {
        Object::Null => Ok(false),
        Object::Dictionary(inner) => {
            check_entries(inner.entries().len(), entries)?;
            Ok(true)
        }
        _ => Err(Error::malformed(what)),
    }
}

/// Parse a Form XObject's `/LastModified` date.
fn last_modified(document: &Document, dict: &Dictionary) -> Result<Option<PdfDate>> {
    let Some(value) = field(document, dict, b"LastModified")? else {
        return Ok(None);
    };
    let Object::String(text) = value else {
        return Err(Error::malformed(
            "a Form XObject /LastModified must be a date string",
        ));
    };
    let text = caps::text(&text)?;
    Ok(Some(PdfDate::parse(&text)?))
}

/// Parse a Form XObject's `/OC` optional-content reference.
fn oc(document: &Document, dict: &Dictionary) -> Result<Option<ObjectId>> {
    match dict.get(b"OC") {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Reference(id)) => {
            // Follow the reference so a dangling or cyclic value is refused
            // like any other malformed entry.
            resolve(document, &Object::Reference(*id))?;
            Ok(Some(*id))
        }
        Some(_) => Err(Error::malformed(
            "a Form XObject /OC must be an indirect reference",
        )),
    }
}

/// Read the dictionary entries of one Form XObject.
pub(super) fn form(
    document: &Document,
    name: String,
    object: Option<ObjectId>,
    dict: &Dictionary,
) -> Result<FormXObjectDetail> {
    check_entries(dict.entries().len(), "a Form XObject dictionary's entries")?;
    let object_type = optional_name(document, dict, b"Type", "an XObject /Type must be a name")?;
    let form_type = match field(document, dict, b"FormType")? {
        None => None,
        Some(Object::Integer(1)) => Some(1),
        Some(_) => {
            return Err(Error::malformed("a Form XObject /FormType must be 1"));
        }
    };
    let bbox = bbox(document, dict)?;
    let matrix = matrix(document, dict)?;
    let resources = resources(document, dict)?;
    let group = group(document, dict)?;
    let reference = reference(document, dict, &name, object)?;
    let metadata = has_metadata(document, dict)?;
    let piece_info = has_dictionary(
        document,
        dict,
        b"PieceInfo",
        "a Form XObject /PieceInfo must be a dictionary",
        "a Form XObject /PieceInfo dictionary's entries",
    )?;
    let last_modified = last_modified(document, dict)?;
    let struct_parent = non_negative_int(
        document,
        dict,
        b"StructParent",
        "a Form XObject /StructParent must be a non-negative integer",
    )?;
    let struct_parents = non_negative_int(
        document,
        dict,
        b"StructParents",
        "a Form XObject /StructParents must be a non-negative integer",
    )?;
    let opi = has_dictionary(
        document,
        dict,
        b"OPI",
        "a Form XObject /OPI must be a dictionary",
        "a Form XObject /OPI dictionary's entries",
    )?;
    let oc = oc(document, dict)?;
    let xobject_name = optional_name(
        document,
        dict,
        b"Name",
        "a Form XObject /Name must be a name",
    )?;
    Ok(FormXObjectDetail {
        name,
        object,
        object_type,
        form_type,
        bbox,
        matrix,
        resources,
        group,
        reference,
        has_metadata: metadata,
        has_piece_info: piece_info,
        last_modified,
        struct_parent,
        struct_parents,
        has_opi: opi,
        oc,
        xobject_name,
    })
}

/// Read the dictionary entries of one PostScript XObject.
pub(super) fn postscript(
    document: &Document,
    name: String,
    object: Option<ObjectId>,
    dict: &Dictionary,
) -> Result<PostScriptXObjectDetail> {
    check_entries(
        dict.entries().len(),
        "a PostScript XObject dictionary's entries",
    )?;
    let object_type = optional_name(document, dict, b"Type", "an XObject /Type must be a name")?;
    let level1 = match field(document, dict, b"Level1")? {
        None => None,
        Some(Object::Boolean(flag)) => Some(flag),
        Some(_) => {
            return Err(Error::malformed(
                "a PostScript XObject /Level1 must be a boolean",
            ));
        }
    };
    Ok(PostScriptXObjectDetail {
        name,
        object,
        object_type,
        level1,
    })
}
