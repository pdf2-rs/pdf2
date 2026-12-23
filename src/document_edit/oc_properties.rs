//! Shared `/OCProperties` overlay helpers for optional-content authoring.

use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// The catalog and `/OCProperties` dictionary of an overlay.
pub(crate) struct OcProperties {
    pub(crate) root_id: ObjectId,
    pub(crate) catalog: Dictionary,
    pub(crate) properties_id: Option<ObjectId>,
    pub(crate) properties: Dictionary,
}

pub(crate) fn root_catalog(edit: &MutableDocument) -> Result<(ObjectId, Dictionary)> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    Ok((root_id, catalog))
}

pub(crate) fn load(edit: &MutableDocument) -> Result<Option<OcProperties>> {
    let (root_id, catalog) = root_catalog(edit)?;
    let Some(value) = catalog.get(b"OCProperties").cloned() else {
        return Ok(None);
    };
    match value {
        Object::Null => Ok(None),
        Object::Reference(id) => {
            let properties = edit
                .get_object(id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("/OCProperties must be a dictionary"))?;
            Ok(Some(OcProperties {
                root_id,
                catalog,
                properties_id: Some(id),
                properties,
            }))
        }
        Object::Dictionary(properties) => Ok(Some(OcProperties {
            root_id,
            catalog,
            properties_id: None,
            properties,
        })),
        _ => Err(Error::malformed("/OCProperties must be a dictionary")),
    }
}

pub(crate) fn load_or_create(edit: &MutableDocument) -> Result<OcProperties> {
    if let Some(state) = load(edit)? {
        return Ok(state);
    }
    let (root_id, catalog) = root_catalog(edit)?;
    let mut properties = Dictionary::new();
    let mut config = Dictionary::new();
    config.insert("BaseState", Object::name("ON"));
    properties.insert("D", Object::Dictionary(config));
    Ok(OcProperties {
        root_id,
        catalog,
        properties_id: None,
        properties,
    })
}

pub(crate) fn save(edit: &mut MutableDocument, state: OcProperties) -> Result<()> {
    match state.properties_id {
        Some(id) => edit.set_object(id, Object::Dictionary(state.properties)),
        None => {
            let mut catalog = state.catalog;
            catalog.insert("OCProperties", Object::Dictionary(state.properties));
            edit.set_object(state.root_id, Object::Dictionary(catalog));
        }
    }
    Ok(())
}

/// Read an array entry that may be direct or indirect; missing/null is empty.
pub(crate) fn array_entry(
    edit: &MutableDocument,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Vec<Object>> {
    let Some(value) = dict.get(key) else {
        return Ok(Vec::new());
    };
    let resolved = match value {
        Object::Reference(id) => edit.get_object(*id)?,
        other => other.clone(),
    };
    match resolved {
        Object::Array(items) => Ok(items),
        Object::Null => Ok(Vec::new()),
        _ => Err(Error::malformed(what)),
    }
}

/// Resolve the `/OCGs` group object ids, requiring indirect references.
pub(crate) fn group_ids(edit: &MutableDocument, properties: &Dictionary) -> Result<Vec<ObjectId>> {
    let entries = array_entry(
        edit,
        properties,
        b"OCGs",
        "/OCProperties /OCGs must be an array",
    )?;
    if entries.len() > 4096 {
        return Err(Error::TooMany {
            what: "/OCProperties /OCGs entries",
            limit: 4096,
        });
    }
    let mut ids = Vec::with_capacity(entries.len());
    for entry in &entries {
        let Object::Reference(id) = entry else {
            return Err(Error::malformed(
                "/OCProperties /OCGs entry must be an indirect reference",
            ));
        };
        ids.push(*id);
    }
    Ok(ids)
}

/// The `/ON` or `/OFF` group references of a configuration dictionary.
pub(crate) fn config_group_ids(
    edit: &MutableDocument,
    config: &Dictionary,
    key: &[u8],
) -> Result<Vec<ObjectId>> {
    let entries = array_entry(
        edit,
        config,
        key,
        "an optional content configuration /ON and /OFF must be arrays",
    )?;
    if entries.len() > 4096 {
        return Err(Error::TooMany {
            what: "optional content configuration entries",
            limit: 4096,
        });
    }
    let mut ids = Vec::with_capacity(entries.len());
    for entry in &entries {
        let Object::Reference(id) = entry else {
            return Err(Error::malformed(
                "an optional content /ON or /OFF entry must be an indirect reference",
            ));
        };
        ids.push(*id);
    }
    Ok(ids)
}

pub(crate) fn write_config_group_ids(config: &mut Dictionary, key: &[u8], ids: &[ObjectId]) {
    if ids.is_empty() {
        config.remove(key);
    } else {
        config.insert(
            key.to_vec(),
            Object::Array(ids.iter().map(|id| Object::Reference(*id)).collect()),
        );
    }
}

/// Update the default `/D` configuration, creating it when absent.
pub(crate) fn update_default(
    edit: &mut MutableDocument,
    properties: &mut Dictionary,
    update: impl FnOnce(&MutableDocument, &mut Dictionary) -> Result<()>,
) -> Result<()> {
    match properties.get(b"D").cloned() {
        None | Some(Object::Null) => {
            let mut config = Dictionary::new();
            config.insert("BaseState", Object::name("ON"));
            update(edit, &mut config)?;
            properties.insert("D", Object::Dictionary(config));
            Ok(())
        }
        Some(Object::Dictionary(mut config)) => {
            update(edit, &mut config)?;
            properties.insert("D", Object::Dictionary(config));
            Ok(())
        }
        Some(Object::Reference(id)) => {
            let mut config = edit
                .get_object(id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("/OCProperties /D must be a dictionary"))?;
            update(edit, &mut config)?;
            edit.set_object(id, Object::Dictionary(config));
            Ok(())
        }
        Some(_) => Err(Error::malformed("/OCProperties /D must be a dictionary")),
    }
}

/// Remove `id` from a configuration's `/ON` and `/OFF` arrays.
pub(crate) fn remove_config_group(
    edit: &MutableDocument,
    config: &mut Dictionary,
    id: ObjectId,
) -> Result<()> {
    for key in [b"ON".as_slice(), b"OFF".as_slice()] {
        let mut ids = config_group_ids(edit, config, key)?;
        let before = ids.len();
        ids.retain(|other| other.number != id.number);
        if ids.len() != before {
            write_config_group_ids(config, key, &ids);
        }
    }
    Ok(())
}
