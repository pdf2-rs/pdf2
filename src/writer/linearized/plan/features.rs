//! Refusal of features whose conditional Annex F hint tables are not written.

use alloc::collections::{BTreeMap, BTreeSet};

use crate::error::Result;
use crate::object::{Dictionary, Object};

use super::unsupported;

pub(super) fn refuse(
    objects: &BTreeMap<u32, Object>,
    catalog: &Dictionary,
    pages: &[u32],
    info: Option<u32>,
) -> Result<()> {
    for (key, what) in [
        (
            b"Outlines".as_slice(),
            "linearized output with outlines requires an outline hint table",
        ),
        (
            b"Threads",
            "linearized output with article threads requires a thread hint table",
        ),
        (
            b"AcroForm",
            "linearized output with an interactive form requires a form hint table",
        ),
        (
            b"StructTreeRoot",
            "linearized output with a logical structure hierarchy requires a structure hint table",
        ),
        (
            b"PageLabels",
            "linearized output with page labels requires a page-label hint table",
        ),
    ] {
        if present(catalog.get(key)) {
            return Err(unsupported(what));
        }
    }
    if present(catalog.get(b"Dests")) {
        return Err(unsupported(
            "linearized output with named destinations requires a named-destination hint table",
        ));
    }
    for (key, what) in [
        (
            b"Dests".as_slice(),
            "linearized output with named destinations requires a named-destination hint table",
        ),
        (
            b"Renditions",
            "linearized output with renditions requires a renditions hint table",
        ),
        (
            b"EmbeddedFiles",
            "linearized output with embedded files requires an embedded-file hint table",
        ),
    ] {
        if names_entry(objects, catalog, key)? {
            return Err(unsupported(what));
        }
    }
    refuse_embedded_objects(objects)?;
    if info.is_some() {
        return Err(unsupported(
            "linearized output with document information requires an information hint table",
        ));
    }
    for id in pages {
        let Some(Object::Dictionary(page)) = objects.get(id) else {
            continue;
        };
        if present(page.get(b"Thumb")) {
            return Err(unsupported(
                "linearized output with thumbnails requires a thumbnail hint table",
            ));
        }
    }
    Ok(())
}

fn refuse_embedded_objects(objects: &BTreeMap<u32, Object>) -> Result<()> {
    fn embedded_type(objects: &BTreeMap<u32, Object>, dict: &Dictionary) -> Result<bool> {
        let Some(mut value) = dict.get(b"Type") else {
            return Ok(false);
        };
        let mut visited = BTreeSet::new();
        for _ in 0..64 {
            match value {
                Object::Name(name) => return Ok(name == b"EmbeddedFile"),
                Object::Reference(id) => {
                    if !visited.insert(id.number) {
                        return Err(unsupported("linearized output with a cyclic stream /Type"));
                    }
                    value = objects.get(&id.number).ok_or_else(|| {
                        unsupported("linearized output with a missing stream /Type")
                    })?;
                }
                _ => return Ok(false),
            }
        }
        Err(unsupported(
            "linearized output with an excessively indirect stream /Type",
        ))
    }
    fn walk_dict(objects: &BTreeMap<u32, Object>, dict: &Dictionary, depth: usize) -> Result<()> {
        if depth > 128 {
            return Err(unsupported(
                "linearized output with an excessively nested associated-file graph",
            ));
        }
        for (key, value) in dict.iter() {
            if (key == b"AF" || key == b"EF") && present(Some(value)) {
                return Err(unsupported(
                    "linearized output with associated or embedded files requires an embedded-file hint table",
                ));
            }
            walk(objects, value, depth + 1)?;
        }
        Ok(())
    }
    fn walk(objects: &BTreeMap<u32, Object>, object: &Object, depth: usize) -> Result<()> {
        match object {
            Object::Dictionary(dict) => walk_dict(objects, dict, depth),
            Object::Array(items) => {
                for item in items {
                    walk(objects, item, depth + 1)?;
                }
                Ok(())
            }
            Object::Stream(stream) => {
                if embedded_type(objects, stream.dict())? {
                    return Err(unsupported(
                        "linearized output with associated or embedded files requires an embedded-file hint table",
                    ));
                }
                walk_dict(objects, stream.dict(), depth)
            }
            _ => Ok(()),
        }
    }
    for object in objects.values() {
        walk(objects, object, 0)?;
    }
    Ok(())
}

fn present(value: Option<&Object>) -> bool {
    value.is_some_and(|value| !value.is_null())
}

fn names_entry(objects: &BTreeMap<u32, Object>, catalog: &Dictionary, key: &[u8]) -> Result<bool> {
    let Some(value) = catalog.get(b"Names") else {
        return Ok(false);
    };
    if value.is_null() {
        return Ok(false);
    }
    let dictionary = match value {
        Object::Dictionary(dict) => Some(dict),
        Object::Reference(id) => objects.get(&id.number).and_then(Object::as_dict),
        _ => None,
    }
    .ok_or_else(|| unsupported("linearized output with an invalid catalog /Names dictionary"))?;
    Ok(present(dictionary.get(key)))
}
