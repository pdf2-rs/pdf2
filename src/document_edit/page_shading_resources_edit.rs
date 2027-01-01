//! Page `/Resources /Shading` shading resource authoring (§8.7.4 Table 77).

use alloc::vec;
use alloc::vec::Vec;

use crate::caps;
use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page_shading_read::{read_shading_dict, validate_shading_resource_entries};
use crate::page_shading_resources::{MAX_SHADING_ENTRIES, ShadingFunction, ShadingResourceEntries};

const MAX_REFERENCE_DEPTH: usize = 32;

fn resolve_chain(edit: &MutableDocument, value: &Object) -> Result<Option<Object>> {
    let mut current = value.clone();
    for _ in 0..MAX_REFERENCE_DEPTH {
        match current {
            Object::Reference(id) => current = edit.get_object(id)?,
            Object::Null => return Ok(None),
            other => return Ok(Some(other)),
        }
    }
    match current {
        Object::Reference(_) => Err(Error::malformed(
            "a shading indirect reference chain is too deep",
        )),
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

/// The page's `/Resources /Shading` map, resolved and validated.
fn shading_map(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let Some(value) = resources.get(b"Shading") else {
        return Ok(Dictionary::new());
    };
    let map = match resolve_chain(edit, value)? {
        None => return Ok(Dictionary::new()),
        Some(Object::Dictionary(map)) => map,
        Some(_) => {
            return Err(Error::malformed("/Resources /Shading must be a dictionary"));
        }
    };
    if map.entries().len() > MAX_SHADING_ENTRIES {
        return Err(Error::TooMany {
            what: "/Shading entries",
            limit: MAX_SHADING_ENTRIES,
        });
    }
    for (name, value) in map.iter() {
        if name.is_empty() {
            return Err(Error::malformed(
                "a /Shading resource name must not be empty",
            ));
        }
        caps::bytes(name)?;
        let Some(resolved) = resolve_chain(edit, value)? else {
            continue;
        };
        let dict = match &resolved {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => stream.dict(),
            _ => {
                return Err(Error::malformed(
                    "a /Shading entry must be a dictionary or stream",
                ));
            }
        };
        read_shading_dict(edit, dict)?;
    }
    Ok(map)
}

enum ExistingShading {
    Dictionary(Dictionary),
    Stream(Dictionary, Vec<u8>),
}

/// The existing named shading dictionary and any stream payload, so an update
/// keeps unrelated keys and an existing shading stream's data.
fn existing_shading(
    edit: &MutableDocument,
    map: &Dictionary,
    key: &[u8],
) -> Result<Option<ExistingShading>> {
    let Some(value) = map.get(key) else {
        return Ok(None);
    };
    match resolve_chain(edit, value)? {
        None => Ok(None),
        Some(Object::Dictionary(dict)) => Ok(Some(ExistingShading::Dictionary(dict))),
        Some(Object::Stream(stream)) => Ok(Some(ExistingShading::Stream(
            stream.dict().clone(),
            stream.data().to_vec(),
        ))),
        Some(_) => Err(Error::malformed(
            "a /Shading entry must be a dictionary or stream",
        )),
    }
}

fn number_array(values: &[f64]) -> Object {
    Object::Array(values.iter().map(|&value| Object::Real(value)).collect())
}

fn store_shadings(
    edit: &mut MutableDocument,
    page_id: ObjectId,
    mut page_dict: Dictionary,
    mut resources: Dictionary,
    map: Dictionary,
) {
    if map.is_empty() {
        resources.remove(b"Shading");
    } else {
        resources.insert("Shading", Object::Dictionary(map));
    }
    page_dict.insert("Resources", Object::Dictionary(resources));
    edit.set_object(page_id, Object::Dictionary(page_dict));
}

fn function_object(edit: &mut MutableDocument, function: &ShadingFunction) -> Result<Object> {
    match function {
        ShadingFunction::Dictionary(dict) => Ok(Object::Dictionary(dict.clone())),
        ShadingFunction::Stream(stream) => {
            let mut stream = stream.clone();
            let length = stream.data().len() as i64;
            stream.dict_mut().insert("Length", Object::Integer(length));
            let id = edit.try_add_object(Object::Stream(stream))?;
            Ok(Object::Reference(id))
        }
    }
}

impl MutableDocument {
    /// Set the `/Resources /Shading` resource named `name` on page `index`
    /// (§8.7.4 Table 77).
    ///
    /// `name` becomes the `/Shading` key and must be non-empty and at most
    /// 4096 bytes. The payload is validated before the document changes:
    /// `shading_type` must be `1..=7` and `color_space` a valid colour-space
    /// name or array; `/Domain`, `/Coords`, `/BBox`, `/Matrix` and `/Decode`
    /// hold finite numbers of the type's arity; a `/Background` holds 1 to 32
    /// finite components; bit depths are in `1..=32`; `/VerticesPerRow` is in
    /// `2..=32769`; function dictionaries are bounded to 4096 entries and
    /// nested stitching functions; and types 1 to 3 require a function, types
    /// 2 and 3 require coordinates, type 5 requires `/VerticesPerRow`, mesh
    /// types require bit depths and `/Decode`, and types 4, 6 and 7 require
    /// `/BitsPerFlag`. Each `Some` entry writes its key and each `None`
    /// removes it. Unrelated keys of an existing named shading dictionary,
    /// other `/Shading` entries and unrelated resources and page entries are
    /// preserved; a supplied function stream is embedded as a fresh indirect
    /// stream object keeping its data, and an existing shading stream keeps
    /// its payload. The shading dictionary, `/Shading` map and `/Resources`
    /// are written as page-local copies so pages sharing resources stay
    /// unchanged; a missing `/Resources` or `/Shading` is created. A direct
    /// page, an out-of-range index, malformed existing resources, maps or
    /// shading entries, and a `/Shading` map at its 4096-entry cap refusing a
    /// new name are refused without changing the document.
    pub fn set_page_shading_resource(
        &mut self,
        index: usize,
        name: &str,
        entries: &ShadingResourceEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "a /Shading resource name must not be empty")?;
        self.atomic(|edit| {
            validate_shading_resource_entries(edit, entries)?;
            let Some(shading_type) = entries.shading_type else {
                return Err(Error::malformed(
                    "a shading resource must specify /ShadingType from 1 to 7",
                ));
            };
            let Some(color_space) = &entries.color_space else {
                return Err(Error::malformed(
                    "a shading resource must specify a /ColorSpace",
                ));
            };
            let (page_id, page_dict, resources) = editable_page_resources(edit, index)?;
            let mut map = shading_map(edit, &resources)?;
            let existing = existing_shading(edit, &map, &key)?;
            let (mut dict, stream_data) = match existing {
                Some(ExistingShading::Dictionary(dict)) => (dict, None),
                Some(ExistingShading::Stream(dict, data)) => (dict, Some(data)),
                None => {
                    if map.entries().len() >= MAX_SHADING_ENTRIES {
                        return Err(Error::TooMany {
                            what: "/Shading entries",
                            limit: MAX_SHADING_ENTRIES,
                        });
                    }
                    (Dictionary::new(), None)
                }
            };
            dict.insert("ShadingType", Object::Integer(i64::from(shading_type)));
            dict.insert("ColorSpace", color_space.clone());
            match &entries.background {
                Some(values) => {
                    dict.insert("Background", number_array(values));
                }
                None => {
                    dict.remove(b"Background");
                }
            }
            match &entries.bbox {
                Some(values) => {
                    dict.insert("BBox", number_array(values));
                }
                None => {
                    dict.remove(b"BBox");
                }
            }
            match entries.anti_alias {
                Some(flag) => {
                    dict.insert("AntiAlias", Object::Boolean(flag));
                }
                None => {
                    dict.remove(b"AntiAlias");
                }
            }
            match &entries.domain {
                Some(values) => {
                    dict.insert("Domain", number_array(values));
                }
                None => {
                    dict.remove(b"Domain");
                }
            }
            match &entries.matrix {
                Some(values) => {
                    dict.insert("Matrix", number_array(values));
                }
                None => {
                    dict.remove(b"Matrix");
                }
            }
            match &entries.function {
                Some(function) => {
                    dict.insert("Function", function_object(edit, function)?);
                }
                None => {
                    dict.remove(b"Function");
                }
            }
            match &entries.extend {
                Some(flags) => {
                    dict.insert(
                        "Extend",
                        Object::Array(vec![Object::Boolean(flags[0]), Object::Boolean(flags[1])]),
                    );
                }
                None => {
                    dict.remove(b"Extend");
                }
            }
            match &entries.coords {
                Some(values) => {
                    dict.insert("Coords", number_array(values));
                }
                None => {
                    dict.remove(b"Coords");
                }
            }
            match entries.bits_per_coordinate {
                Some(bits) => {
                    dict.insert("BitsPerCoordinate", Object::Integer(i64::from(bits)));
                }
                None => {
                    dict.remove(b"BitsPerCoordinate");
                }
            }
            match entries.bits_per_component {
                Some(bits) => {
                    dict.insert("BitsPerComponent", Object::Integer(i64::from(bits)));
                }
                None => {
                    dict.remove(b"BitsPerComponent");
                }
            }
            match entries.bits_per_flag {
                Some(bits) => {
                    dict.insert("BitsPerFlag", Object::Integer(i64::from(bits)));
                }
                None => {
                    dict.remove(b"BitsPerFlag");
                }
            }
            match &entries.decode {
                Some(values) => {
                    dict.insert("Decode", number_array(values));
                }
                None => {
                    dict.remove(b"Decode");
                }
            }
            match entries.vertices_per_row {
                Some(vertices) => {
                    dict.insert("VerticesPerRow", Object::Integer(i64::from(vertices)));
                }
                None => {
                    dict.remove(b"VerticesPerRow");
                }
            }
            if dict.entries().len() > MAX_SHADING_ENTRIES {
                return Err(Error::TooMany {
                    what: "a shading dictionary's entries",
                    limit: MAX_SHADING_ENTRIES,
                });
            }
            match stream_data {
                Some(data) => {
                    let mut stream = Stream::new(dict, data);
                    let length = stream.data().len() as i64;
                    stream.dict_mut().insert("Length", Object::Integer(length));
                    let id = edit.try_add_object(Object::Stream(stream))?;
                    map.insert(key, Object::Reference(id));
                }
                None => {
                    map.insert(key, Object::Dictionary(dict));
                }
            }
            store_shadings(edit, page_id, page_dict, resources, map);
            Ok(())
        })
    }

    /// Remove the `/Resources /Shading` resource named `name` from page
    /// `index` (§8.7.4 Table 77).
    ///
    /// The name is validated like
    /// [`set_page_shading_resource`](Self::set_page_shading_resource). Other
    /// `/Shading` entries and unrelated resources and page entries are
    /// preserved; an emptied `/Shading` dictionary is removed. The
    /// `/Resources` and `/Shading` maps are written as page-local copies. An
    /// absent resource map, shading map or named entry is left untouched; a
    /// direct page, an out-of-range index and malformed existing resources,
    /// maps or shading entries are refused without changing the document.
    pub fn clear_page_shading_resource(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "a /Shading resource name must not be empty")?;
        self.atomic(|edit| {
            let (page_id, page_dict, resources) = editable_page_resources(edit, index)?;
            let mut map = shading_map(edit, &resources)?;
            if map.remove(&key).is_none() {
                return Ok(());
            }
            store_shadings(edit, page_id, page_dict, resources, map);
            Ok(())
        })
    }
}
