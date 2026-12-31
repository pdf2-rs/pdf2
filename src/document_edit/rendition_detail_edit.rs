//! Common rendition dictionary detail authoring (§13.2.3.1 Tables 277 and
//! 278).
//!
//! [`set_rendition_detail`](MutableDocument::set_rendition_detail) rewrites
//! `/Type`, `/N`, `/MH` and `/BE` while preserving `/S` and every unrelated
//! key; [`clear_rendition_detail`](MutableDocument::clear_rendition_detail)
//! removes those four optional entries and keeps `/S` and every unrelated key.

use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::rendition_detail::{
    MAX_RENDITION_DETAIL_ENTRIES, RenditionDetail, rendition_kind, validate_mh_be,
};

enum Target {
    Dictionary,
    Stream(Vec<u8>),
}

fn target_and_dict(edit: &MutableDocument, id: ObjectId) -> Result<(Target, Dictionary)> {
    match edit.get_object(id)? {
        Object::Dictionary(dict) => Ok((Target::Dictionary, dict)),
        Object::Stream(stream) => {
            let dict = stream.dict().clone();
            let data = stream.data().to_vec();
            Ok((Target::Stream(data), dict))
        }
        _ => Err(Error::malformed(
            "a rendition is not a rendition dictionary",
        )),
    }
}

fn check_entries(dict: &Dictionary) -> Result<()> {
    if dict.entries().len() > MAX_RENDITION_DETAIL_ENTRIES {
        return Err(Error::TooMany {
            what: "a rendition dictionary's entries",
            limit: MAX_RENDITION_DETAIL_ENTRIES,
        });
    }
    Ok(())
}

fn write(edit: &mut MutableDocument, id: ObjectId, target: Target, dict: Dictionary) {
    match target {
        Target::Dictionary => edit.set_object(id, Object::Dictionary(dict)),
        Target::Stream(data) => edit.set_object(id, Object::Stream(Stream::new(dict, data))),
    }
}

fn validate_detail(edit: &MutableDocument, detail: &RenditionDetail) -> Result<()> {
    if let Some(object_type) = &detail.object_type {
        caps::check_text(object_type)?;
        if object_type != "Rendition" {
            return Err(Error::malformed(
                "a rendition dictionary's /Type must be /Rendition",
            ));
        }
    }
    if let Some(name) = &detail.name {
        caps::check_text(name)?;
    }
    if let Some(mh) = &detail.mh {
        validate_mh_be(edit, mh)?;
    }
    if let Some(be) = &detail.be {
        validate_mh_be(edit, be)?;
    }
    Ok(())
}

impl MutableDocument {
    /// Replace the `/Type`, `/N`, `/MH` and `/BE` entries of the rendition
    /// dictionary `id` (§13.2.3.1 Tables 277 and 278).
    ///
    /// The object must already be a rendition dictionary or stream dictionary
    /// whose `/S` is `/MR` or `/SR`; `/S` itself and every unrelated entry
    /// (for example a media clip `/C`, play parameters `/P` or an extension
    /// key) are preserved. `detail.kind` must match the dictionary's existing
    /// `/S`. `Some` values are written; `None` removes that optional entry.
    /// An `/Type` of `Some` must be `Rendition`; `/N` must be within the text
    /// cap; `/MH` and `/BE` must be dictionaries with at most 4096 entries,
    /// each `/C` media criteria dictionary also capped at 4096 entries. The
    /// resulting rendition dictionary is capped at 4096 entries. Validation
    /// completes before the overlay changes; a refusal leaves the document
    /// unchanged.
    pub fn set_rendition_detail(&mut self, id: ObjectId, detail: &RenditionDetail) -> Result<()> {
        validate_detail(self, detail)?;
        let (target, mut dict) = target_and_dict(self, id)?;
        check_entries(&dict)?;
        if rendition_kind(self, &dict)? != detail.kind {
            return Err(Error::malformed(
                "a rendition detail's /S must match the existing rendition type",
            ));
        }
        match &detail.object_type {
            Some(_) => {
                dict.insert("Type", Object::name("Rendition"));
            }
            None => {
                dict.remove(b"Type");
            }
        }
        match &detail.name {
            Some(name) => {
                dict.insert("N", text_string(name)?);
            }
            None => {
                dict.remove(b"N");
            }
        }
        match &detail.mh {
            Some(mh) => {
                dict.insert("MH", Object::Dictionary(mh.clone()));
            }
            None => {
                dict.remove(b"MH");
            }
        }
        match &detail.be {
            Some(be) => {
                dict.insert("BE", Object::Dictionary(be.clone()));
            }
            None => {
                dict.remove(b"BE");
            }
        }
        check_entries(&dict)?;
        write(self, id, target, dict);
        Ok(())
    }

    /// Remove the common optional entries `/Type`, `/N`, `/MH` and `/BE` from
    /// the rendition dictionary `id` (§13.2.3.1 Tables 277 and 278).
    ///
    /// `/S` and every unrelated key are preserved, and a stream rendition
    /// dictionary keeps its stream bytes. The object must be a rendition
    /// dictionary or stream dictionary whose `/S` is `/MR` or `/SR`, and the
    /// dictionary is capped at 4096 entries. Validation completes before the
    /// overlay changes; a refusal leaves the document unchanged.
    pub fn clear_rendition_detail(&mut self, id: ObjectId) -> Result<()> {
        let (target, mut dict) = target_and_dict(self, id)?;
        check_entries(&dict)?;
        rendition_kind(self, &dict)?;
        for key in [&b"Type"[..], b"N", b"MH", b"BE"] {
            dict.remove(key);
        }
        write(self, id, target, dict);
        Ok(())
    }
}
