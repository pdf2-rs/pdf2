//! `/Sound` action dictionaries (§12.6.4.14 Table 212) and sound streams
//! (Table 294).

use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// One `/Sound` action (§12.6.4.14 Table 212).
#[derive(Debug, Clone, PartialEq)]
pub struct SoundAction {
    /// The indirect reference to the `/Sound` stream (Table 294).
    pub sound: ObjectId,
    /// Playback volume in `-1.0..=1.0`; absent in the dictionary defaults to
    /// `1.0`.
    pub volume: f64,
}

impl Document {
    /// The `/Sound` actions of the page's annotations, aligned to `/Annots`.
    ///
    /// Only `/Link` annotations whose `/A` dictionary has `/S /Sound` produce
    /// `Some`; every other annotation and every other action produces `None`.
    /// A malformed `/Sound` action, a `/Sound` entry that is not an indirect
    /// reference to a valid `/Sound` stream (Table 294) or a `/Volume` outside
    /// `-1.0..=1.0` is refused.
    pub fn page_annotation_sound_actions(&self, index: usize) -> Result<Vec<Option<SoundAction>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let resolved = self.resolve_shallow(Some(entry))?;
            let Some(Object::Dictionary(dict)) = resolved else {
                out.push(None);
                continue;
            };
            let subtype = self.resolve_shallow(dict.get(b"Subtype"))?;
            if subtype.as_ref().and_then(Object::as_name) != Some(b"Link".as_slice()) {
                out.push(None);
                continue;
            }
            let action = self.resolve_shallow(dict.get(b"A"))?;
            let Some(Object::Dictionary(action)) = action else {
                out.push(None);
                continue;
            };
            if !is_sound_action(self, &action)? {
                out.push(None);
                continue;
            }
            out.push(Some(sound_action_from_dict(self, &action)?));
        }
        Ok(out)
    }
}

/// Whether an action dictionary's `/S` names `/Sound`.
pub(crate) fn is_sound_action<S: ObjectSource + ?Sized>(
    source: &S,
    action: &Dictionary,
) -> Result<bool> {
    let kind = source.resolve_shallow(action.get(b"S"))?;
    Ok(kind.as_ref().and_then(Object::as_name) == Some(b"Sound".as_slice()))
}

/// Parse and validate a `/Sound` action dictionary.
pub(crate) fn sound_action_from_dict<S: ObjectSource + ?Sized>(
    source: &S,
    action: &Dictionary,
) -> Result<SoundAction> {
    if action.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /Sound action dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let Some(Object::Reference(sound)) = action.get(b"Sound") else {
        return Err(Error::malformed(
            "a /Sound action /Sound must be an indirect reference",
        ));
    };
    validate_sound_stream(source, *sound)?;
    let volume = match source.resolve_shallow(action.get(b"Volume"))? {
        None | Some(Object::Null) => 1.0,
        Some(Object::Integer(value)) => value as f64,
        Some(Object::Real(value)) if value.is_finite() => value,
        Some(_) => {
            return Err(Error::malformed(
                "a /Sound action /Volume must be a number between -1 and 1",
            ));
        }
    };
    if !volume.is_finite() || !(-1.0..=1.0).contains(&volume) {
        return Err(Error::malformed(
            "a /Sound action /Volume must be a number between -1 and 1",
        ));
    }
    Ok(SoundAction {
        sound: *sound,
        volume,
    })
}

/// Validate that `id` names a `/Sound` stream with `/Type /Sound` and valid
/// `/R`, `/C` and `/B` entries (Table 294).
pub(crate) fn validate_sound_stream<S: ObjectSource + ?Sized>(
    source: &S,
    id: ObjectId,
) -> Result<()> {
    let object = source.get_object(id)?;
    let Object::Stream(stream) = &object else {
        return Err(Error::malformed(
            "a /Sound action /Sound must reference a sound stream",
        ));
    };
    let dict = stream.dict();
    if dict.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a sound stream dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    match source.resolve_shallow(dict.get(b"Type"))? {
        Some(Object::Name(name)) if name.as_slice() == b"Sound" => {}
        _ => {
            return Err(Error::malformed("a sound stream /Type must be /Sound"));
        }
    }
    let rate = match source.resolve_shallow(dict.get(b"R"))? {
        Some(Object::Integer(value)) => value as f64,
        Some(Object::Real(value)) if value.is_finite() => value,
        _ => {
            return Err(Error::malformed(
                "a sound stream /R must be a positive number",
            ));
        }
    };
    if !rate.is_finite() || rate <= 0.0 {
        return Err(Error::malformed(
            "a sound stream /R must be a positive number",
        ));
    }
    for key in [b"C".as_slice(), b"B".as_slice()] {
        match source.resolve_shallow(dict.get(key))? {
            Some(Object::Integer(value)) if value > 0 => {}
            _ => {
                return Err(Error::malformed(
                    "a sound stream /C and /B must be positive integers",
                ));
            }
        }
    }
    if let Some(encoding) = source.resolve_shallow(dict.get(b"E"))?
        && !matches!(encoding, Object::Null | Object::Name(_))
    {
        return Err(Error::malformed("a sound stream /E must be a name"));
    }
    Ok(())
}
