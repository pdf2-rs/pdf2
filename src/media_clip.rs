//! Media clip dictionaries (§13.2.4, Tables 284–289).
//!
//! A media clip dictionary carries the required `/S` subtype (`/MCD` media
//! clip data or `/MCS` media clip section), the optional `/Type`
//! (`MediaClip`) and `/N` name. Media clip data adds `/D` (a file
//! specification or Form XObject stream), `/CT` content type, `/P` media
//! permissions, `/Alt` multi-language text, `/PL` media players and `/MH` /
//! `/BE` dictionaries; a media clip section adds `/D` (the next-level media
//! object), `/Alt` and `/MH` / `/BE`. [`Document::media_clip_detail`] reads
//! one media clip object by id, validating those types and entry caps.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum entries accepted in a media clip dictionary, its `/P`, `/PL`,
/// `/MH` and `/BE` dictionaries, and its `/Alt` array.
pub(crate) const MAX_MEDIA_CLIP_DETAIL_ENTRIES: usize = MAX_ACTION_ENTRIES;

/// Deepest indirect reference chain followed while resolving a media clip
/// entry.
const MAX_INDIRECT_CHAIN: usize = 16;

/// The `/S` media clip subtype (§13.2.4 Table 284).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaClipKind {
    /// `/MCD`: media clip data.
    Data,
    /// `/MCS`: media clip section.
    Section,
}

/// The entries of a media clip dictionary (§13.2.4 Tables 284–289).
///
/// The common entries are [`MediaClipKind`], [`MediaClipDetail::object_type`]
/// and [`MediaClipDetail::name`]. For [`MediaClipKind::Data`],
/// [`MediaClipDetail::data`] is a file specification or Form XObject stream
/// and the `/CT`, `/P` and `/PL` entries are read; for
/// [`MediaClipKind::Section`], [`MediaClipDetail::data`] is the next-level
/// media object and those entries are `None`. [`MediaClipDetail::mh`] and
/// [`MediaClipDetail::be`] are the raw `/MH` and `/BE` dictionaries.
///
/// Unknown entries are left on the dictionary and preserved by authoring.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaClipDetail {
    /// `/Type`: `Some("MediaClip")` when present, `None` when absent. Only the
    /// name `/MediaClip` is accepted.
    pub object_type: Option<String>,
    /// `/S`: the media clip subtype, `/MCD` or `/MCS` (required).
    pub kind: MediaClipKind,
    /// `/N`: the media clip name decoded as text, `None` when absent.
    pub name: Option<String>,
    /// `/D`: for `/MCD`, the media data as a file specification or Form
    /// XObject stream; for `/MCS`, the next-level media object. `None` when
    /// absent.
    pub data: Option<Object>,
    /// `/CT`: the content type (MIME type) of the media data, `None` when
    /// absent or for `/MCS`.
    pub content_type: Option<String>,
    /// `/P`: the media permissions dictionary, `None` when absent or for
    /// `/MCS`.
    pub permissions: Option<MediaPermissions>,
    /// `/Alt`: the multi-language alternative text pairs, `None` when absent.
    pub alternate_text: Option<Vec<AlternateText>>,
    /// `/PL`: the media players dictionary, `None` when absent or for `/MCS`.
    pub players: Option<Dictionary>,
    /// `/MH`: the must-honour dictionary, `None` when absent.
    pub mh: Option<Dictionary>,
    /// `/BE`: the best-effort dictionary, `None` when absent.
    pub be: Option<Dictionary>,
}

/// A media permissions dictionary (§13.2.4.2 Table 286).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaPermissions {
    /// `/Type`: `Some("MediaPermissions")` when present, `None` when absent.
    pub object_type: Option<String>,
    /// `/TF`: the temporary-file permission (`TEMPNEVER`, `TEMPEXTRACT`,
    /// `TEMPACCESS` or `TEMPALWAYS`), `None` when absent.
    pub temporary_file: Option<String>,
}

/// One `/Alt` language/text pair (§14.9.2.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlternateText {
    /// The language identifier, `None` for the default-language entry (an
    /// empty string).
    pub language: Option<String>,
    /// The alternative text.
    pub text: String,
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
                        "a cyclic indirect reference in a media clip dictionary",
                    ));
                }
                if seen.len() >= MAX_INDIRECT_CHAIN {
                    return Err(Error::malformed(
                        "an indirect reference chain in a media clip dictionary is too deep",
                    ));
                }
                seen.push(id);
                current = source.get_object(id)?;
            }
            other => return Ok(other),
        }
    }
}

/// Read and validate the required `/S` media clip subtype.
fn media_clip_kind<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<MediaClipKind> {
    let Some(value) = dict.get(b"S") else {
        return Err(Error::malformed("a media clip dictionary needs /S"));
    };
    let name = match resolve_entry(source, value)? {
        Object::Name(name) => caps::bytes(&name)?,
        _ => {
            return Err(Error::malformed(
                "a media clip dictionary's /S must be a name",
            ));
        }
    };
    match name.as_str() {
        "MCD" => Ok(MediaClipKind::Data),
        "MCS" => Ok(MediaClipKind::Section),
        _ => Err(Error::malformed(
            "a media clip dictionary's /S must be /MCD or /MCS",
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
            if name != "MediaClip" {
                return Err(Error::malformed(
                    "a media clip dictionary's /Type must be /MediaClip",
                ));
            }
            Ok(Some(name))
        }
        _ => Err(Error::malformed(
            "a media clip dictionary's /Type must be a name",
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
            "a media clip dictionary's /N must be a text string",
        )),
    }
}

fn read_data<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    kind: MediaClipKind,
) -> Result<Option<Object>> {
    let Some(value) = dict.get(b"D") else {
        return Ok(None);
    };
    let value = resolve_entry(source, value)?;
    match value {
        Object::Null => Ok(None),
        Object::Dictionary(_) => Ok(Some(value)),
        Object::Stream(_) if kind == MediaClipKind::Data => Ok(Some(value)),
        _ => Err(Error::malformed(match kind {
            MediaClipKind::Data => {
                "a media clip data dictionary's /D must be a file specification or stream"
            }
            MediaClipKind::Section => "a media clip section dictionary's /D must be a dictionary",
        })),
    }
}

fn read_content_type<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<String>> {
    let Some(value) = dict.get(b"CT") else {
        return Ok(None);
    };
    match resolve_entry(source, value)? {
        Object::Null => Ok(None),
        Object::String(string) => Ok(Some(caps::text(&string)?)),
        _ => Err(Error::malformed(
            "a media clip data dictionary's /CT must be a text string",
        )),
    }
}

fn read_permissions<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<MediaPermissions>> {
    let Some(value) = dict.get(b"P") else {
        return Ok(None);
    };
    let dict = match resolve_entry(source, value)? {
        Object::Null => return Ok(None),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "a media clip data dictionary's /P must be a dictionary",
            ));
        }
    };
    if dict.entries().len() > MAX_MEDIA_CLIP_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what: "a media clip /P media permissions dictionary's entries",
            limit: MAX_MEDIA_CLIP_DETAIL_ENTRIES,
        });
    }
    let object_type = match dict.get(b"Type") {
        Some(value) => match resolve_entry(source, value)? {
            Object::Null => None,
            Object::Name(name) => {
                let name = caps::bytes(&name)?;
                if name != "MediaPermissions" {
                    return Err(Error::malformed(
                        "a media clip /P /Type must be /MediaPermissions",
                    ));
                }
                Some(name)
            }
            _ => {
                return Err(Error::malformed("a media clip /P /Type must be a name"));
            }
        },
        None => None,
    };
    let temporary_file = match dict.get(b"TF") {
        Some(value) => match resolve_entry(source, value)? {
            Object::Null => None,
            Object::String(string) => Some(caps::text(&string)?),
            _ => {
                return Err(Error::malformed(
                    "a media clip /P /TF must be a text string",
                ));
            }
        },
        None => None,
    };
    Ok(Some(MediaPermissions {
        object_type,
        temporary_file,
    }))
}

fn read_alternate_text<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<Vec<AlternateText>>> {
    let Some(value) = dict.get(b"Alt") else {
        return Ok(None);
    };
    let items = match resolve_entry(source, value)? {
        Object::Null => return Ok(None),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a media clip dictionary's /Alt must be an array",
            ));
        }
    };
    if items.len() > MAX_MEDIA_CLIP_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what: "a media clip /Alt array's entries",
            limit: MAX_MEDIA_CLIP_DETAIL_ENTRIES,
        });
    }
    let (pairs, remainder) = items.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(Error::malformed(
            "a media clip /Alt array must contain language/text pairs",
        ));
    }
    let mut out = Vec::with_capacity(pairs.len());
    let mut languages: Vec<String> = Vec::new();
    for pair in pairs {
        let language = match &pair[0] {
            Object::String(string) => {
                let language = caps::text(string)?;
                if language.is_empty() {
                    None
                } else {
                    if languages.contains(&language) {
                        return Err(Error::malformed(
                            "a media clip /Alt array repeats a language identifier",
                        ));
                    }
                    languages.push(language.clone());
                    Some(language)
                }
            }
            _ => {
                return Err(Error::malformed(
                    "a media clip /Alt language identifier must be a text string",
                ));
            }
        };
        let text = match &pair[1] {
            Object::String(string) => caps::text(string)?,
            _ => {
                return Err(Error::malformed(
                    "a media clip /Alt text must be a text string",
                ));
            }
        };
        out.push(AlternateText { language, text });
    }
    Ok(Some(out))
}

fn read_players<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(b"PL") else {
        return Ok(None);
    };
    match resolve_entry(source, value)? {
        Object::Null => Ok(None),
        Object::Dictionary(players) => {
            if players.entries().len() > MAX_MEDIA_CLIP_DETAIL_ENTRIES {
                return Err(Error::TooMany {
                    what: "a media clip /PL media players dictionary's entries",
                    limit: MAX_MEDIA_CLIP_DETAIL_ENTRIES,
                });
            }
            Ok(Some(players))
        }
        _ => Err(Error::malformed(
            "a media clip data dictionary's /PL must be a dictionary",
        )),
    }
}

fn read_mh_be<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    kind: MediaClipKind,
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let mh_be = match resolve_entry(source, value)? {
        Object::Null => return Ok(None),
        Object::Dictionary(mh_be) => mh_be,
        _ => return Err(Error::malformed(what)),
    };
    if mh_be.entries().len() > MAX_MEDIA_CLIP_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what: "a media clip /MH or /BE dictionary's entries",
            limit: MAX_MEDIA_CLIP_DETAIL_ENTRIES,
        });
    }
    match kind {
        MediaClipKind::Data => {
            if let Some(value) = mh_be.get(b"BU") {
                match resolve_entry(source, value)? {
                    Object::Null | Object::String(_) => {}
                    _ => {
                        return Err(Error::malformed(
                            "a media clip /MH or /BE /BU must be a text string",
                        ));
                    }
                }
            }
        }
        MediaClipKind::Section => {
            for offset in [b"B", b"E"] {
                if let Some(value) = mh_be.get(offset) {
                    match resolve_entry(source, value)? {
                        Object::Null | Object::Dictionary(_) => {}
                        _ => {
                            return Err(Error::malformed(
                                "a media clip /MH or /BE /B or /E must be a dictionary",
                            ));
                        }
                    }
                }
            }
        }
    }
    Ok(Some(mh_be))
}

/// Read the details of a media clip dictionary or stream dictionary.
pub(crate) fn read_media_clip_detail<S: ObjectSource + ?Sized>(
    source: &S,
    object: &Object,
) -> Result<MediaClipDetail> {
    let dict = match object {
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "a media clip is not a media clip dictionary",
            ));
        }
    };
    if dict.entries().len() > MAX_MEDIA_CLIP_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what: "a media clip dictionary's entries",
            limit: MAX_MEDIA_CLIP_DETAIL_ENTRIES,
        });
    }
    let kind = media_clip_kind(source, dict)?;
    let data = read_data(source, dict, kind)?;
    let (content_type, permissions, players) = match kind {
        MediaClipKind::Data => (
            read_content_type(source, dict)?,
            read_permissions(source, dict)?,
            read_players(source, dict)?,
        ),
        MediaClipKind::Section => (None, None, None),
    };
    Ok(MediaClipDetail {
        object_type: read_type(source, dict)?,
        kind,
        name: read_name(source, dict)?,
        data,
        content_type,
        permissions,
        alternate_text: read_alternate_text(source, dict)?,
        players,
        mh: read_mh_be(
            source,
            dict,
            b"MH",
            kind,
            "a media clip dictionary's /MH must be a dictionary",
        )?,
        be: read_mh_be(
            source,
            dict,
            b"BE",
            kind,
            "a media clip dictionary's /BE must be a dictionary",
        )?,
    })
}

impl Document {
    /// Read one media clip dictionary's details (§13.2.4 Tables 284–289).
    ///
    /// The object must be a media clip dictionary with `/S` set to `/MCD`
    /// (media clip data) or `/MCS` (media clip section). When present,
    /// `/Type` must be `/MediaClip` and `/N` must be a text string. `/D`
    /// must be a file specification or Form XObject stream for `/MCD`, and a
    /// dictionary for `/MCS`. `/CT`, `/P`, `/PL`, `/Alt`, `/MH` and `/BE`
    /// are read for `/MCD`; `/Alt`, `/MH` and `/BE` for `/MCS`. `null`
    /// optional entries read as absent. Names and text strings are capped at
    /// the crate text cap, and the media clip, `/P`, `/PL`, `/MH`, `/BE` and
    /// `/Alt` entries at 4096.
    pub fn media_clip_detail(&self, id: ObjectId) -> Result<MediaClipDetail> {
        let object = self.get_object(id)?;
        read_media_clip_detail(self, &object)
    }
}
