//! Common rendition dictionary details (§13.2.3.1 Tables 277 and 278).
//!
//! A rendition dictionary carries the required `/S` rendition type (`/MR`
//! media rendition or `/SR` selector rendition), the optional `/Type`
//! (`Rendition`), the optional `/N` name, and the optional `/MH` and `/BE`
//! dictionaries. Both `/MH` and `/BE` are dictionaries, and Table 278 defines
//! their `/C` media criteria dictionary entry. [`Document::rendition_detail`]
//! reads one rendition object by id, validating those types and entry caps.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum entries accepted in a rendition dictionary, its `/MH` or `/BE`
/// dictionary, and their `/C` media criteria dictionaries.
pub(crate) const MAX_RENDITION_DETAIL_ENTRIES: usize = MAX_ACTION_ENTRIES;

/// Deepest indirect reference chain followed while resolving a rendition
/// entry.
const MAX_INDIRECT_CHAIN: usize = 16;

/// The `/S` rendition type of a rendition dictionary (§13.2.3.1 Table 277).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenditionKind {
    /// `/MR`: a media rendition.
    Media,
    /// `/SR`: a selector rendition.
    Selector,
}

/// The common entries of a rendition dictionary (§13.2.3.1 Table 277).
///
/// Unknown and type-specific keys (such as a media rendition's `/C` media clip
/// or an unrelated entry) are left on the dictionary and preserved by
/// authoring.
#[derive(Debug, Clone, PartialEq)]
pub struct RenditionDetail {
    /// `/Type`: `Some("Rendition")` when present, `None` when absent. Only the
    /// name `/Rendition` is accepted.
    pub object_type: Option<String>,
    /// `/S`: the rendition type, `/MR` or `/SR` (required).
    pub kind: RenditionKind,
    /// `/N`: the rendition name decoded as text, `None` when absent.
    pub name: Option<String>,
    /// `/MH`: the media hash dictionary (Table 278), `None` when absent.
    pub mh: Option<Dictionary>,
    /// `/BE`: the best-effort dictionary (Table 278), which is a dictionary
    /// rather than an array, `None` when absent.
    pub be: Option<Dictionary>,
}

/// Follow indirect references to `value`, refusing cycles and chains deeper
/// than 16 entries.
pub(crate) fn resolve_entry<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<Object> {
    let mut current = value.clone();
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        match current {
            Object::Reference(raw_id) => {
                let id = source.canonical_id(raw_id);
                if seen.contains(&id) {
                    return Err(Error::malformed(
                        "a cyclic indirect reference in a rendition dictionary",
                    ));
                }
                if seen.len() >= MAX_INDIRECT_CHAIN {
                    return Err(Error::malformed(
                        "an indirect reference chain in a rendition dictionary is too deep",
                    ));
                }
                seen.push(id);
                current = source.get_object(id)?;
            }
            other => return Ok(other),
        }
    }
}

/// Read and validate the required `/S` rendition type.
pub(crate) fn rendition_kind<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<RenditionKind> {
    let Some(value) = dict.get(b"S") else {
        return Err(Error::malformed("a rendition dictionary needs /S"));
    };
    let name = match resolve_entry(source, value)? {
        Object::Name(name) => caps::bytes(&name)?,
        _ => {
            return Err(Error::malformed(
                "a rendition dictionary's /S must be a name",
            ));
        }
    };
    match name.as_str() {
        "MR" => Ok(RenditionKind::Media),
        "SR" => Ok(RenditionKind::Selector),
        _ => Err(Error::malformed(
            "a rendition dictionary's /S must be /MR or /SR",
        )),
    }
}

fn read_type<S: ObjectSource + ?Sized>(source: &S, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"Type") else {
        return Ok(None);
    };
    match resolve_entry(source, value)? {
        Object::Null => Ok(None),
        Object::Name(name) => {
            let name = caps::bytes(&name)?;
            if name != "Rendition" {
                return Err(Error::malformed(
                    "a rendition dictionary's /Type must be /Rendition",
                ));
            }
            Ok(Some(name))
        }
        _ => Err(Error::malformed(
            "a rendition dictionary's /Type must be a name",
        )),
    }
}

fn read_name<S: ObjectSource + ?Sized>(source: &S, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"N") else {
        return Ok(None);
    };
    match resolve_entry(source, value)? {
        Object::Null => Ok(None),
        Object::String(string) => Ok(Some(caps::text(&string)?)),
        _ => Err(Error::malformed(
            "a rendition dictionary's /N must be a text string",
        )),
    }
}

/// Validate one rendition `/MH` or `/BE` dictionary (Table 278): at most 4096
/// entries and, when `/C` is present, a `/C` media criteria dictionary with at
/// most 4096 entries. Unknown entries are allowed.
pub(crate) fn validate_mh_be<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<()> {
    if dict.entries().len() > MAX_RENDITION_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what: "a rendition MH/BE dictionary's entries",
            limit: MAX_RENDITION_DETAIL_ENTRIES,
        });
    }
    if let Some(value) = dict.get(b"C") {
        match resolve_entry(source, value)? {
            Object::Null => {}
            Object::Dictionary(criteria) => {
                if criteria.entries().len() > MAX_RENDITION_DETAIL_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a rendition MH/BE /C media criteria dictionary's entries",
                        limit: MAX_RENDITION_DETAIL_ENTRIES,
                    });
                }
            }
            _ => {
                return Err(Error::malformed(
                    "a rendition MH/BE dictionary's /C must be a dictionary",
                ));
            }
        }
    }
    Ok(())
}

fn read_mh_be<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve_entry(source, value)? {
        Object::Null => Ok(None),
        Object::Dictionary(mh_be) => {
            validate_mh_be(source, &mh_be)?;
            Ok(Some(mh_be))
        }
        _ => Err(Error::malformed(what)),
    }
}

/// Read the common Table 277 details of a rendition dictionary or stream
/// dictionary.
pub(crate) fn read_rendition_detail<S: ObjectSource + ?Sized>(
    source: &S,
    object: &Object,
) -> Result<RenditionDetail> {
    let dict = match object {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => stream.dict(),
        _ => {
            return Err(Error::malformed(
                "a rendition is not a rendition dictionary",
            ));
        }
    };
    if dict.entries().len() > MAX_RENDITION_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what: "a rendition dictionary's entries",
            limit: MAX_RENDITION_DETAIL_ENTRIES,
        });
    }
    Ok(RenditionDetail {
        object_type: read_type(source, dict)?,
        kind: rendition_kind(source, dict)?,
        name: read_name(source, dict)?,
        mh: read_mh_be(
            source,
            dict,
            b"MH",
            "a rendition dictionary's /MH must be a dictionary",
        )?,
        be: read_mh_be(
            source,
            dict,
            b"BE",
            "a rendition dictionary's /BE must be a dictionary",
        )?,
    })
}

impl Document {
    /// Read one rendition dictionary's common details (§13.2.3.1 Tables 277
    /// and 278).
    ///
    /// The object must be a rendition dictionary or stream dictionary, with
    /// `/S` set to `/MR` (media rendition) or `/SR` (selector rendition). When
    /// present, `/Type` must be `/Rendition` and `/N` must be a text string.
    /// `/MH` and `/BE` must be dictionaries; each may carry a `/C` media
    /// criteria dictionary. `null` optional entries read as absent. Names and
    /// text strings are capped at the crate text cap, and the rendition
    /// dictionary, `/MH`, `/BE` and `/C` dictionaries at 4096 entries.
    pub fn rendition_detail(&self, id: ObjectId) -> Result<RenditionDetail> {
        let object = self.get_object(id)?;
        read_rendition_detail(self, &object)
    }
}
