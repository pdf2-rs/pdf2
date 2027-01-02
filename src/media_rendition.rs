//! Media rendition dictionaries (§13.2.3.2, Table 279).
//!
//! A media rendition dictionary has `/S` set to `/MR` and carries the common
//! rendition entries (§13.2.3.1 Tables 277 and 278) plus the additional
//! Table 279 entries: a required `/C` media clip dictionary reference, an
//! optional `/P` media play parameters dictionary reference, and an optional
//! `/SP` media screen parameters dictionary reference.
//! [`Document::media_rendition`] reads one media rendition object by id,
//! validating the common entries and the additional references.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::rendition_detail::{MAX_RENDITION_DETAIL_ENTRIES, RenditionKind, read_rendition_detail};

/// Deepest indirect reference chain followed while resolving a media
/// rendition entry.
const MAX_INDIRECT_CHAIN: usize = 16;

/// A media rendition dictionary (§13.2.3.2, Table 279).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaRendition {
    /// `/Type`: `Some("Rendition")` when present, `None` when absent. Only
    /// the name `/Rendition` is accepted.
    pub object_type: Option<String>,
    /// `/S`: the rendition type, always [`RenditionKind::Media`] (`/MR`).
    pub kind: RenditionKind,
    /// `/N`: the rendition name decoded as text, `None` when absent.
    pub name: Option<String>,
    /// `/MH`: the media hash dictionary (Table 278), `None` when absent.
    pub mh: Option<Dictionary>,
    /// `/BE`: the best-effort dictionary (Table 278), `None` when absent.
    pub be: Option<Dictionary>,
    /// `/C`: the canonical indirect object id of the media clip dictionary
    /// (§13.2.4), required.
    pub clip: ObjectId,
    /// `/P`: the canonical indirect object id of the media play parameters
    /// dictionary (§13.2.5), `None` when absent or `null`.
    pub play: Option<ObjectId>,
    /// `/SP`: the canonical indirect object id of the media screen parameters
    /// dictionary (§13.2.6), `None` when absent or `null`.
    pub screen: Option<ObjectId>,
}

/// Resolve `value` through indirect references to the object it names,
/// returning the canonical id of the last reference and the resolved object.
/// Refuses cycles and chains deeper than 16 entries.
fn resolve_object<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<(ObjectId, Object)> {
    let mut current = value.clone();
    let mut last = None;
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        match current {
            Object::Reference(raw_id) => {
                let id = source.canonical_id(raw_id);
                if seen.contains(&id) {
                    return Err(Error::malformed(
                        "a cyclic indirect reference in a media rendition",
                    ));
                }
                if seen.len() >= MAX_INDIRECT_CHAIN {
                    return Err(Error::malformed(
                        "an indirect reference chain in a media rendition is too deep",
                    ));
                }
                seen.push(id);
                last = Some(id);
                current = source.get_object(id)?;
            }
            other => {
                let Some(id) = last else {
                    return Err(Error::malformed(what));
                };
                return Ok((id, other));
            }
        }
    }
}

fn check_entries(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.entries().len() > MAX_RENDITION_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_RENDITION_DETAIL_ENTRIES,
        });
    }
    Ok(())
}

/// Validate the media clip dictionary `object` referenced by a media
/// rendition's `/C` (§13.2.4): a dictionary or stream dictionary whose `/S`
/// is `/MCD` or `/MCS` and whose `/Type`, when present, is `/MediaClip`.
fn validate_media_clip<S: ObjectSource + ?Sized>(source: &S, object: &Object) -> Result<()> {
    let dict = match object {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => stream.dict(),
        _ => {
            return Err(Error::malformed(
                "a media rendition's /C must reference a media clip dictionary",
            ));
        }
    };
    check_entries(dict, "a media clip dictionary's entries")?;
    let Some(value) = dict.get(b"S") else {
        return Err(Error::malformed("a media clip dictionary needs /S"));
    };
    let kind = match source.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) => caps::bytes(&name)?,
        _ => {
            return Err(Error::malformed(
                "a media clip dictionary's /S must be a name",
            ));
        }
    };
    if kind != "MCD" && kind != "MCS" {
        return Err(Error::malformed(
            "a media clip dictionary's /S must be /MCD or /MCS",
        ));
    }
    if let Some(value) = dict.get(b"Type") {
        let object_type = match source.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) => caps::bytes(&name)?,
            _ => {
                return Err(Error::malformed(
                    "a media clip dictionary's /Type must be a name",
                ));
            }
        };
        if object_type != "MediaClip" {
            return Err(Error::malformed(
                "a media clip dictionary's /Type must be /MediaClip",
            ));
        }
    }
    Ok(())
}

fn media_clip_reference<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<ObjectId> {
    let Some(value) = dict.get(b"C") else {
        return Err(Error::malformed(
            "a media rendition needs a /C media clip reference",
        ));
    };
    let (id, object) = resolve_object(
        source,
        value,
        "a media rendition's /C must be an indirect reference",
    )?;
    validate_media_clip(source, &object)?;
    Ok(id)
}

fn optional_reference<S: ObjectSource + ?Sized>(
    source: &S,
    value: Option<&Object>,
    what: &'static str,
    entries_what: &'static str,
) -> Result<Option<ObjectId>> {
    let Some(value) = value else {
        return Ok(None);
    };
    if matches!(value, Object::Null) {
        return Ok(None);
    }
    let (id, object) = resolve_object(source, value, what)?;
    match object {
        Object::Dictionary(dict) => check_entries(&dict, entries_what)?,
        Object::Stream(stream) => check_entries(stream.dict(), entries_what)?,
        _ => return Err(Error::malformed(what)),
    }
    Ok(Some(id))
}

fn read_media_rendition<S: ObjectSource + ?Sized>(
    source: &S,
    id: ObjectId,
) -> Result<MediaRendition> {
    let id = source.canonical_id(id);
    let object = source.get_object(id)?;
    let detail = read_rendition_detail(source, &object)?;
    if detail.kind != RenditionKind::Media {
        return Err(Error::malformed("a media rendition's /S must be /MR"));
    }
    let dict = match &object {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => stream.dict(),
        _ => {
            return Err(Error::malformed(
                "a media rendition is not a rendition dictionary",
            ));
        }
    };
    let clip = media_clip_reference(source, dict)?;
    let play = optional_reference(
        source,
        dict.get(b"P"),
        "a media rendition's /P must be an indirect reference to a media play parameters dictionary",
        "a media play parameters dictionary's entries",
    )?;
    let screen = optional_reference(
        source,
        dict.get(b"SP"),
        "a media rendition's /SP must be an indirect reference to a media screen parameters dictionary",
        "a media screen parameters dictionary's entries",
    )?;
    Ok(MediaRendition {
        object_type: detail.object_type,
        kind: detail.kind,
        name: detail.name,
        mh: detail.mh,
        be: detail.be,
        clip,
        play,
        screen,
    })
}

impl Document {
    /// Read one media rendition dictionary's details (§13.2.3.2, Table 279).
    ///
    /// The object must be a rendition dictionary or stream dictionary whose
    /// `/S` is `/MR`; the common `/Type`, `/N`, `/MH` and `/BE` entries are
    /// validated as by [`Document::rendition_detail`]. `/C` is required and
    /// must be an indirect reference to a media clip dictionary (§13.2.4)
    /// whose `/S` is `/MCD` or `/MCS` and whose `/Type`, when present, is
    /// `/MediaClip`. `/P` and `/SP`, when present and not `null`, must be
    /// indirect references to dictionaries or streams. Indirect reference
    /// chains are followed up to 16 entries; cycles and deeper chains are
    /// refused. The rendition, media clip, play parameters and screen
    /// parameters dictionaries are each capped at 4096 entries.
    pub fn media_rendition(&self, id: ObjectId) -> Result<MediaRendition> {
        read_media_rendition(self, id)
    }
}
