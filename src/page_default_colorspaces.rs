//! Page `/Resources /ColorSpace` default device colour-space entries
//! `/DefaultGray`, `/DefaultRGB` and `/DefaultCMYK` (§8.6.5.6 Table 74).
//!
//! [`Document::page_default_color_spaces`] reads and validates the three
//! entries from a page's effective resources. The parallel
//! [`PageDefaultColorSpaces`] model is also the authoring payload for
//! [`crate::MutableDocument::set_page_default_color_spaces`] and
//! [`crate::MutableDocument::clear_page_default_color_spaces`], which preserve every
//! other named `/ColorSpace` resource and unrelated `/Resources` entry.

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// The three `/ColorSpace` keys that name a default device colour space
/// (§8.6.5.6 Table 74).
pub(crate) const DEFAULT_COLOR_SPACE_KEYS: [&[u8]; 3] =
    [b"DefaultGray", b"DefaultRGB", b"DefaultCMYK"];

/// Most entries in one `/Resources /ColorSpace` dictionary.
pub(crate) const MAX_COLOR_SPACE_ENTRIES: usize = 4096;
/// Most nested direct objects one colour-space value may carry.
const MAX_COLOR_SPACE_NODES: usize = 65_536;
/// Deepest nested direct array or dictionary inside one colour-space value.
const MAX_COLOR_SPACE_DEPTH: usize = 32;
/// Longest chain of indirect references followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;

/// One default device colour-space entry in a page's `/Resources /ColorSpace`
/// dictionary (§8.6.5.6 Table 74).
#[derive(Debug, Clone, PartialEq)]
pub struct PageDefaultColorSpaceEntry {
    /// Object id the entry resolved through, when the `/ColorSpace` value was
    /// an indirect reference.
    pub object_id: Option<ObjectId>,
    /// The colour space replacing the device space: a colour-space family
    /// name or colour-space array, with an indirect entry value resolved.
    /// References nested inside an array (such as an `/ICCBased` profile
    /// stream) are preserved.
    pub color_space: Object,
}

/// Page default device colour-space entries (§8.6.5.6 Table 74).
///
/// Each field is `Some` when the matching `/DefaultGray`, `/DefaultRGB` or
/// `/DefaultCMYK` entry is present, and `None` when it is absent or explicitly
/// `null`. Authoring writes every `Some` entry and removes every `None` entry
/// while preserving all other `/ColorSpace` names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageDefaultColorSpaces {
    /// `/DefaultGray` replacement for DeviceGray.
    pub gray: Option<PageDefaultColorSpaceEntry>,
    /// `/DefaultRGB` replacement for DeviceRGB.
    pub rgb: Option<PageDefaultColorSpaceEntry>,
    /// `/DefaultCMYK` replacement for DeviceCMYK.
    pub cmyk: Option<PageDefaultColorSpaceEntry>,
}

fn checked_name(name: &[u8], empty: &'static str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::malformed(empty));
    }
    if name.len() > caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a colour space name",
            limit: caps::MAX_TEXT_BYTES,
        });
    }
    Ok(())
}

fn count_nodes(object: &Object, depth: usize, nodes: &mut usize) -> Result<()> {
    if depth > MAX_COLOR_SPACE_DEPTH {
        return Err(Error::TooMany {
            what: "a colour space value's nesting depth",
            limit: MAX_COLOR_SPACE_DEPTH,
        });
    }
    *nodes = nodes.saturating_add(1);
    let nested: &[Object] = match object {
        Object::Array(items) => {
            *nodes = nodes.saturating_add(items.len());
            items
        }
        Object::Dictionary(dict) => {
            *nodes = nodes.saturating_add(dict.entries().len());
            if *nodes > MAX_COLOR_SPACE_NODES {
                return Err(Error::TooMany {
                    what: "a colour space value's entries",
                    limit: MAX_COLOR_SPACE_NODES,
                });
            }
            for (_, value) in dict.iter() {
                count_nodes(value, depth + 1, nodes)?;
            }
            return Ok(());
        }
        Object::Stream(stream) => {
            *nodes = nodes.saturating_add(stream.dict().entries().len());
            if *nodes > MAX_COLOR_SPACE_NODES {
                return Err(Error::TooMany {
                    what: "a colour space value's entries",
                    limit: MAX_COLOR_SPACE_NODES,
                });
            }
            for (_, value) in stream.dict().iter() {
                count_nodes(value, depth + 1, nodes)?;
            }
            return Ok(());
        }
        _ => &[],
    };
    if *nodes > MAX_COLOR_SPACE_NODES {
        return Err(Error::TooMany {
            what: "a colour space value's entries",
            limit: MAX_COLOR_SPACE_NODES,
        });
    }
    for item in nested {
        count_nodes(item, depth + 1, nodes)?;
    }
    Ok(())
}

/// Validate one resolved colour-space value: a non-empty bounded name or a
/// bounded colour-space array whose first entry is a family name.
pub(crate) fn validate_default_color_space(value: &Object) -> Result<()> {
    match value {
        Object::Name(name) => checked_name(name, "a colour space name must not be empty"),
        Object::Array(items) => {
            if items.is_empty() {
                return Err(Error::malformed("a colour space array must not be empty"));
            }
            if items.len() > MAX_COLOR_SPACE_ENTRIES {
                return Err(Error::TooMany {
                    what: "a colour space array",
                    limit: MAX_COLOR_SPACE_ENTRIES,
                });
            }
            match &items[0] {
                Object::Name(name) => {
                    checked_name(name, "a colour space family name must not be empty")?
                }
                _ => {
                    return Err(Error::malformed(
                        "a colour space array must begin with a colour space family name",
                    ));
                }
            }
            let mut nodes = 0usize;
            for item in items {
                count_nodes(item, 1, &mut nodes)?;
            }
            Ok(())
        }
        _ => Err(Error::malformed(
            "a colour space entry must be a name or an array",
        )),
    }
}

pub(crate) fn resolve_chain<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    too_deep: &'static str,
) -> Result<Option<Object>> {
    let mut current = value.clone();
    for _ in 0..MAX_REFERENCE_DEPTH {
        match current {
            Object::Reference(id) => current = source.get_object(id)?,
            Object::Null => return Ok(None),
            other => return Ok(Some(other)),
        }
    }
    match current {
        Object::Reference(_) => Err(Error::malformed(too_deep)),
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

/// Read and validate a page's `/Resources /ColorSpace` dictionary.
pub(crate) fn read_colour_space_map<S: ObjectSource + ?Sized>(
    source: &S,
    resources: &Dictionary,
) -> Result<Option<Dictionary>> {
    let Some(value) = resources.get(b"ColorSpace") else {
        return Ok(None);
    };
    let map = match resolve_chain(
        source,
        value,
        "/Resources /ColorSpace indirect reference chain is too deep",
    )? {
        None => return Ok(None),
        Some(Object::Dictionary(map)) => map,
        Some(_) => {
            return Err(Error::malformed(
                "/Resources /ColorSpace must be a dictionary",
            ));
        }
    };
    if map.entries().len() > MAX_COLOR_SPACE_ENTRIES {
        return Err(Error::TooMany {
            what: "/ColorSpace entries",
            limit: MAX_COLOR_SPACE_ENTRIES,
        });
    }
    for (name, _) in map.iter() {
        checked_name(name, "a /ColorSpace resource name must not be empty")?;
    }
    Ok(Some(map))
}

/// Validate every value of an already-read `/ColorSpace` map. A `null` value
/// is treated as absent; indirect values are resolved only for validation.
pub(crate) fn validate_colour_space_map_values<S: ObjectSource + ?Sized>(
    source: &S,
    map: &Dictionary,
) -> Result<()> {
    for (_, value) in map.iter() {
        match value {
            Object::Null => {}
            Object::Reference(_) => {
                if let Some(resolved) = resolve_chain(
                    source,
                    value,
                    "a /ColorSpace value indirect reference chain is too deep",
                )? {
                    validate_default_color_space(&resolved)?;
                }
            }
            direct => validate_default_color_space(direct)?,
        }
    }
    Ok(())
}

fn entry<S: ObjectSource + ?Sized>(
    source: &S,
    map: &Dictionary,
    key: &[u8],
) -> Result<Option<PageDefaultColorSpaceEntry>> {
    let Some(value) = map.get(key) else {
        return Ok(None);
    };
    let object_id = match value {
        Object::Reference(id) => Some(*id),
        _ => None,
    };
    let Some(color_space) = resolve_chain(
        source,
        value,
        "a default colour space indirect reference chain is too deep",
    )?
    else {
        return Ok(None);
    };
    validate_default_color_space(&color_space)?;
    Ok(Some(PageDefaultColorSpaceEntry {
        object_id,
        color_space,
    }))
}

impl Document {
    /// Read page `index`'s `/Resources /ColorSpace` default device colour-space
    /// entries (§8.6.5.6 Table 74).
    ///
    /// Returns the page's effective (including inherited) `/DefaultGray`,
    /// `/DefaultRGB` and `/DefaultCMYK` entries, resolving indirect resource
    /// dictionaries and entry values. An absent or `null` `/Resources`,
    /// `/ColorSpace` or default entry yields `None` for that slot; an indirect
    /// entry records its object id in
    /// [`PageDefaultColorSpaceEntry::object_id`]. Each colour space must be a
    /// non-empty bounded name or a bounded colour-space array beginning with a
    /// family name; nested references inside arrays are preserved. A
    /// non-dictionary `/ColorSpace`, over-cap map or array, empty resource key
    /// or malformed value is refused.
    pub fn page_default_color_spaces(&self, index: usize) -> Result<PageDefaultColorSpaces> {
        let resources = match self.with_page(index, |page| Ok(page.resources.clone()))? {
            Some(resources) => resources,
            None => return Ok(PageDefaultColorSpaces::default()),
        };
        let Some(map) = read_colour_space_map(self, &resources)? else {
            return Ok(PageDefaultColorSpaces::default());
        };
        validate_colour_space_map_values(self, &map)?;
        Ok(PageDefaultColorSpaces {
            gray: entry(self, &map, b"DefaultGray")?,
            rgb: entry(self, &map, b"DefaultRGB")?,
            cmyk: entry(self, &map, b"DefaultCMYK")?,
        })
    }
}
