//! Sound object stream dictionaries (§13.3, Table 305).
//!
//! A sound object is a stream whose dictionary names the sampling rate, channel
//! count, sample width, encoding and optional compression format. The parallel
//! [`SoundObject`] model fills in the Table 305 defaults, so an absent `/C`,
//! `/B` or `/E` reads as one channel, eight bits and `/Raw`.

use alloc::string::String;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most entries a sound object or compression parameter dictionary may carry.
pub const SOUND_OBJECT_MAX_ENTRIES: usize = 4096;

/// The `/E` encoding format names a sound object may carry.
pub const SOUND_ENCODINGS: [&str; 4] = ["Raw", "Signed", "muLaw", "ALaw"];

/// The `/E` sample encoding format of a sound object (§13.3, Table 305).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundEncoding {
    /// Unsigned samples (`Raw`), the default.
    Raw,
    /// Signed samples (`Signed`).
    Signed,
    /// 8-bit µ-law samples (`muLaw`).
    MuLaw,
    /// 8-bit A-law samples (`ALaw`).
    ALaw,
}

impl SoundEncoding {
    /// The `/E` name of this encoding.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Raw => "Raw",
            Self::Signed => "Signed",
            Self::MuLaw => "muLaw",
            Self::ALaw => "ALaw",
        }
    }

    /// Parse an `/E` name; returns `None` for any other name.
    pub fn from_name(name: &[u8]) -> Option<Self> {
        match name {
            b"Raw" => Some(Self::Raw),
            b"Signed" => Some(Self::Signed),
            b"muLaw" => Some(Self::MuLaw),
            b"ALaw" => Some(Self::ALaw),
            _ => None,
        }
    }
}

/// A sound object's stream dictionary entries (§13.3, Table 305).
///
/// `/C`, `/B` and `/E` are always filled in with their Table 305 defaults;
/// `/CO` and `/CP` are absent as `None` unless the stream is compressed.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundObject {
    /// `/R`: the sampling rate in samples per second; positive and finite.
    pub rate: f64,
    /// `/C`: the number of sound channels; defaults to 1 and must be positive.
    pub channels: u32,
    /// `/B`: the number of bits per sample; defaults to 8 and must be positive.
    pub bits_per_sample: u32,
    /// `/E`: the sample encoding; defaults to [`SoundEncoding::Raw`].
    pub encoding: SoundEncoding,
    /// `/CO`: the compression format name, when the stream is compressed.
    pub compression: Option<String>,
    /// `/CP`: the compression format parameters, when the stream is
    /// compressed.
    pub compression_parameters: Option<Dictionary>,
}

impl SoundObject {
    /// Validate the Table 305 entry values and bounds.
    ///
    /// The sampling rate must be positive and finite, the channel count and
    /// bits per sample positive, the compression name non-empty and within the
    /// crate's text cap, and compression parameters at most 4096 entries.
    pub fn validate(&self) -> Result<()> {
        if !self.rate.is_finite() || self.rate <= 0.0 {
            return Err(Error::malformed(
                "a sound object /R must be a positive number",
            ));
        }
        if self.channels == 0 {
            return Err(Error::malformed(
                "a sound object /C must be a positive integer",
            ));
        }
        if self.bits_per_sample == 0 {
            return Err(Error::malformed(
                "a sound object /B must be a positive integer",
            ));
        }
        if let Some(compression) = &self.compression {
            if compression.is_empty() {
                return Err(Error::malformed("a sound object /CO must not be empty"));
            }
            caps::check_text(compression)?;
        }
        if let Some(params) = &self.compression_parameters
            && params.entries().len() > SOUND_OBJECT_MAX_ENTRIES
        {
            return Err(Error::TooMany {
                what: "a sound object /CP dictionary's entries",
                limit: SOUND_OBJECT_MAX_ENTRIES,
            });
        }
        Ok(())
    }
}

fn positive_integer(value: i64, what: &'static str) -> Result<u32> {
    if value <= 0 {
        return Err(Error::malformed(what));
    }
    u32::try_from(value).map_err(|_| Error::malformed(what))
}

impl Document {
    /// Read the sound object described by the stream at `id` (§13.3,
    /// Table 305).
    ///
    /// The object must be a stream with `/Type /Sound` and a positive finite
    /// `/R`. Absent optional entries take their Table 305 defaults: one
    /// channel, eight bits per sample and `/Raw` encoding. A malformed entry,
    /// an unknown encoding name, a compression name over the text cap or a
    /// dictionary over 4096 entries is refused.
    pub fn sound_object(&self, id: ObjectId) -> Result<SoundObject> {
        let object = self.get_object(id)?;
        let Object::Stream(stream) = &object else {
            return Err(Error::malformed("a sound object must be a stream"));
        };
        let dict = stream.dict();
        if dict.entries().len() > SOUND_OBJECT_MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a sound object dictionary's entries",
                limit: SOUND_OBJECT_MAX_ENTRIES,
            });
        }
        match self.resolve_shallow(dict.get(b"Type"))? {
            Some(Object::Name(name)) if name.as_slice() == b"Sound" => {}
            _ => {
                return Err(Error::malformed("a sound object /Type must be /Sound"));
            }
        }
        let rate = match self.resolve_shallow(dict.get(b"R"))? {
            Some(Object::Integer(value)) => value as f64,
            Some(Object::Real(value)) if value.is_finite() => value,
            _ => {
                return Err(Error::malformed(
                    "a sound object /R must be a positive number",
                ));
            }
        };
        if !rate.is_finite() || rate <= 0.0 {
            return Err(Error::malformed(
                "a sound object /R must be a positive number",
            ));
        }
        let channels = match self.resolve_shallow(dict.get(b"C"))? {
            None | Some(Object::Null) => 1,
            Some(Object::Integer(value)) => {
                positive_integer(value, "a sound object /C must be a positive integer")?
            }
            _ => {
                return Err(Error::malformed(
                    "a sound object /C must be a positive integer",
                ));
            }
        };
        let bits_per_sample = match self.resolve_shallow(dict.get(b"B"))? {
            None | Some(Object::Null) => 8,
            Some(Object::Integer(value)) => {
                positive_integer(value, "a sound object /B must be a positive integer")?
            }
            _ => {
                return Err(Error::malformed(
                    "a sound object /B must be a positive integer",
                ));
            }
        };
        let encoding = match self.resolve_shallow(dict.get(b"E"))? {
            None | Some(Object::Null) => SoundEncoding::Raw,
            Some(Object::Name(name)) => SoundEncoding::from_name(&name).ok_or_else(|| {
                Error::malformed("a sound object /E must be Raw, Signed, muLaw or ALaw")
            })?,
            _ => {
                return Err(Error::malformed("a sound object /E must be a name"));
            }
        };
        let compression = match self.resolve_shallow(dict.get(b"CO"))? {
            None | Some(Object::Null) => None,
            Some(Object::Name(name)) => {
                let name = caps::bytes(&name)?;
                if name.is_empty() {
                    return Err(Error::malformed("a sound object /CO must not be empty"));
                }
                Some(name)
            }
            _ => {
                return Err(Error::malformed("a sound object /CO must be a name"));
            }
        };
        let compression_parameters = match self.resolve_shallow(dict.get(b"CP"))? {
            None | Some(Object::Null) => None,
            Some(Object::Dictionary(params)) => {
                if params.entries().len() > SOUND_OBJECT_MAX_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a sound object /CP dictionary's entries",
                        limit: SOUND_OBJECT_MAX_ENTRIES,
                    });
                }
                Some(params)
            }
            _ => {
                return Err(Error::malformed("a sound object /CP must be a dictionary"));
            }
        };
        Ok(SoundObject {
            rate,
            channels,
            bits_per_sample,
            encoding,
            compression,
            compression_parameters,
        })
    }
}
