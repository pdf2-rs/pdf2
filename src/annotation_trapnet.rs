//! Trap network annotation details (§12.5.6.21, Table 366/403).
//!
//! [`Document::trapnet_annotations`] reads each `/Subtype /TrapNet`
//! annotation's `/LastModified`, `/Version`, `/AnnotStates` and
//! `/FontFauxing` entries in `/Annots` order. Authoring lives in
//! [`MutableDocument::add_trapnet_annotation`](crate::MutableDocument::add_trapnet_annotation)
//! and [`MutableDocument::clear_page_annotation_trapnet`](crate::MutableDocument::clear_page_annotation_trapnet).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// Most entries one TrapNet array may carry.
pub(crate) const MAX_TRAPNET_ENTRIES: usize = 4096;
/// Most bytes a `/LastModified` date string may carry.
pub(crate) const MAX_TRAPNET_DATE: usize = 64;

fn validate_trapnet_date(text: &str) -> Result<()> {
    if text.len() > MAX_TRAPNET_DATE {
        return Err(Error::TooMany {
            what: "a TrapNet annotation /LastModified date",
            limit: MAX_TRAPNET_DATE,
        });
    }
    crate::date::PdfDate::parse(text)?;
    Ok(())
}

fn validate_trapnet_state(state: &str) -> Result<()> {
    if state.is_empty() {
        return Err(Error::malformed(
            "a TrapNet annotation /AnnotStates name must not be empty",
        ));
    }
    if state.len() > crate::caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a name-key string",
            limit: crate::caps::MAX_TEXT_BYTES,
        });
    }
    if state.chars().any(char::is_control) {
        return Err(Error::malformed(
            "a TrapNet annotation /AnnotStates name must not contain control characters",
        ));
    }
    Ok(())
}

/// One `/TrapNet` annotation's details (§12.5.6.21, Table 366/403).
#[derive(Debug, Clone, PartialEq)]
pub struct TrapNetAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/LastModified` date string, when present.
    pub last_modified: Option<String>,
    /// The `/Version` object references, in stored order; empty when absent.
    pub version: Vec<ObjectId>,
    /// The `/AnnotStates` appearance state names, in stored order; a `None`
    /// element preserves a `/null` entry for an annotation without `/AS`.
    pub annot_states: Vec<Option<String>>,
    /// The `/FontFauxing` font dictionary references; empty when absent.
    pub font_fauxing: Vec<ObjectId>,
}

/// Details for authoring a `/TrapNet` annotation
/// ([`MutableDocument::add_trapnet_annotation`](crate::MutableDocument::add_trapnet_annotation)).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrapNetProperties {
    /// `/LastModified` PDF date (§7.9.4); `None` omits the entry.
    pub last_modified: Option<String>,
    /// `/Version` indirect object references; empty omits the entry.
    pub version: Vec<ObjectId>,
    /// `/AnnotStates` appearance state names (`None` writes `null`); empty
    /// omits the entry.
    pub annot_states: Vec<Option<String>>,
    /// `/FontFauxing` font dictionary references; empty omits the entry.
    pub font_fauxing: Vec<ObjectId>,
}

/// Require `id` to reference a dictionary carrying `/Type /Font`, resolving
/// `/Type` one level through `source`.
///
/// An unresolved reference, a non-dictionary target, a missing `/Type`, and a
/// `/Type` that is not the name `/Font` are refused with [`Error::Malformed`].
/// A target dictionary with more than [`MAX_TRAPNET_ENTRIES`] entries is
/// refused with [`Error::TooMany`].
pub(crate) fn validate_trapnet_font<S>(source: &S, id: ObjectId) -> Result<()>
where
    S: crate::document::ObjectSource + ?Sized,
{
    let Object::Dictionary(dict) = source.get_object(id)? else {
        return Err(Error::malformed(
            "a TrapNet /FontFauxing entry must reference a font dictionary",
        ));
    };
    if dict.entries().len() > MAX_TRAPNET_ENTRIES {
        return Err(Error::TooMany {
            what: "a TrapNet /FontFauxing font dictionary",
            limit: MAX_TRAPNET_ENTRIES,
        });
    }
    match source.resolve_shallow(dict.get(b"Type"))? {
        Some(Object::Name(name)) if name.as_slice() == b"Font" => Ok(()),
        _ => Err(Error::malformed(
            "a TrapNet /FontFauxing font dictionary must have /Type /Font",
        )),
    }
}

fn read_references(document: &Document, value: &Object) -> Result<Vec<ObjectId>> {
    let resolved = document
        .resolve_shallow(Some(value))?
        .unwrap_or(Object::Null);
    let items = match resolved {
        Object::Null => return Ok(Vec::new()),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a TrapNet annotation /Version and /FontFauxing must be arrays",
            ));
        }
    };
    if items.len() > MAX_TRAPNET_ENTRIES {
        return Err(Error::TooMany {
            what: "TrapNet annotation entries",
            limit: MAX_TRAPNET_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Object::Reference(id) => out.push(id),
            _ => {
                return Err(Error::malformed(
                    "a TrapNet annotation /Version and /FontFauxing entry must be an indirect reference",
                ));
            }
        }
    }
    Ok(out)
}

fn read_states(
    document: &Document,
    dict: &crate::object::Dictionary,
) -> Result<Vec<Option<String>>> {
    let Some(value) = dict.get(b"AnnotStates") else {
        return Ok(Vec::new());
    };
    let resolved = document
        .resolve_shallow(Some(value))?
        .unwrap_or(Object::Null);
    let items = match resolved {
        Object::Null => return Ok(Vec::new()),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a TrapNet annotation /AnnotStates must be an array",
            ));
        }
    };
    if items.len() > MAX_TRAPNET_ENTRIES {
        return Err(Error::TooMany {
            what: "TrapNet annotation entries",
            limit: MAX_TRAPNET_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(match document.resolve_shallow(Some(&item))? {
            None | Some(Object::Null) => None,
            Some(Object::Name(name)) => {
                let state = crate::caps::bytes(&name)?;
                validate_trapnet_state(&state)?;
                Some(state)
            }
            _ => {
                return Err(Error::malformed(
                    "a TrapNet annotation /AnnotStates entry must be a name or null",
                ));
            }
        });
    }
    Ok(out)
}

impl Document {
    /// Read every `/TrapNet` annotation on page `index`, in `/Annots` order.
    ///
    /// Non-`TrapNet` annotations are skipped. `/LastModified` accepts a PDF
    /// date string (§7.9.4); an absent or null value reads as `None`, and any
    /// other type or an invalid date is refused. `/Version`, `/AnnotStates`
    /// and `/FontFauxing` must be arrays when present and not null, with at
    /// most 4096 entries each. `/Version` and `/FontFauxing` entries must be
    /// indirect references, and every `/FontFauxing` reference must resolve to
    /// an existing `/Type /Font` dictionary; `/AnnotStates` entries must be
    /// name objects or null.
    pub fn trapnet_annotations(&self, index: usize) -> Result<Vec<TrapNetAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "TrapNet" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let last_modified = match dict.get(b"LastModified") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::String(text)) => {
                        let date = crate::caps::text(&text)?;
                        validate_trapnet_date(&date)?;
                        Some(date)
                    }
                    _ => {
                        return Err(Error::malformed(
                            "a TrapNet annotation /LastModified must be a date string",
                        ));
                    }
                },
            };
            let version = match dict.get(b"Version") {
                Some(value) => read_references(self, value)?,
                None => Vec::new(),
            };
            let annot_states = read_states(self, &dict)?;
            let font_fauxing = match dict.get(b"FontFauxing") {
                Some(value) => {
                    let ids = read_references(self, value)?;
                    for id in &ids {
                        validate_trapnet_font(self, *id)?;
                    }
                    ids
                }
                None => Vec::new(),
            };
            out.push(TrapNetAnnotation {
                id,
                rect,
                last_modified,
                version,
                annot_states,
                font_fauxing,
            });
        }
        Ok(out)
    }
}
