//! Movie activation dictionaries (§13.4, Table 307).
//!
//! A `/Movie` annotation may carry an `/A` activation dictionary describing
//! when and how its movie plays. The model is a parallel type so existing
//! annotation matches keep compiling.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::movie_activation_codec::{
    parse_boolean, parse_mode, parse_number, parse_position, parse_scale, parse_time,
};
use crate::object::{Dictionary, Object};

/// Most entries a movie activation or `/Movie` annotation dictionary may carry.
pub const MOVIE_ACTIVATION_MAX_ENTRIES: usize = 4096;

/// The `/Mode` names a movie activation dictionary may carry.
pub const MOVIE_MODES: [&str; 4] = ["Once", "Open", "Repeat", "Palindrome"];

/// The play mode for playing a movie (§13.4, Table 307).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovieMode {
    /// Play once and stop.
    Once,
    /// Play and leave the movie controller bar open.
    Open,
    /// Play repeatedly from beginning to end until stopped.
    Repeat,
    /// Play continuously forward and backward until stopped.
    Palindrome,
}

impl MovieMode {
    /// The `/Mode` name of this mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::Open => "Open",
            Self::Repeat => "Repeat",
            Self::Palindrome => "Palindrome",
        }
    }

    /// Parse a `/Mode` name; returns `None` for any other name.
    pub fn from_name(name: &[u8]) -> Option<Self> {
        match name {
            b"Once" => Some(Self::Once),
            b"Open" => Some(Self::Open),
            b"Repeat" => Some(Self::Repeat),
            b"Palindrome" => Some(Self::Palindrome),
            _ => None,
        }
    }
}

/// A `/Start` or `/Duration` time value (§13.4, Table 307).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovieTime {
    /// A non-negative time value in the movie's own time base.
    Value(i64),
    /// A time value with an explicit time scale in units per second.
    Scaled {
        /// Non-negative time value.
        value: i64,
        /// Positive time scale in units per second.
        timescale: i64,
    },
}

/// A `/FWScale` magnification factor: a pair of positive integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovieScale {
    /// Positive numerator of the magnification factor.
    pub numerator: i64,
    /// Positive denominator of the magnification factor.
    pub denominator: i64,
}

/// A `/FWPosition` floating-window position, each coordinate from 0.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovieWindowPosition {
    /// Relative horizontal position on the screen, 0.0 to 1.0.
    pub horizontal: f64,
    /// Relative vertical position on the screen, 0.0 to 1.0.
    pub vertical: f64,
}

/// A movie activation dictionary (§13.4, Table 307).
///
/// Each field is `None` when its entry is absent; the specification defaults
/// are not filled in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MovieActivation {
    /// `/Start`: the starting time, or `None` to play from the beginning.
    pub start: Option<MovieTime>,
    /// `/Duration`: the duration of the segment to play, or `None` for the end.
    pub duration: Option<MovieTime>,
    /// `/Rate`: the initial play speed; negative plays backward.
    pub rate: Option<f64>,
    /// `/Volume`: the initial sound volume, from -1.0 to 1.0.
    pub volume: Option<f64>,
    /// `/ShowControls`: whether the movie controller bar is displayed.
    pub show_controls: Option<bool>,
    /// `/Mode`: the play mode.
    pub mode: Option<MovieMode>,
    /// `/Synchronous`: whether the movie plays synchronously with other events.
    pub synchronous: Option<bool>,
    /// `/FWScale`: the floating-window magnification factor.
    pub fw_scale: Option<MovieScale>,
    /// `/FWPosition`: the floating-window position on the screen.
    pub fw_position: Option<MovieWindowPosition>,
}

impl MovieActivation {
    /// Validate every present entry against the Table 307 bounds.
    ///
    /// Times must be non-negative, time scales positive, `/Rate` finite,
    /// `/Volume` in -1.0 to 1.0, `/FWScale` a pair of positive integers and
    /// `/FWPosition` a pair of coordinates in 0.0 to 1.0.
    pub fn validate(&self) -> Result<()> {
        if let Some(start) = self.start {
            validate_time(start, "a movie activation /Start must be non-negative")?;
        }
        if let Some(duration) = self.duration {
            validate_time(
                duration,
                "a movie activation /Duration must be non-negative",
            )?;
        }
        if let Some(rate) = self.rate
            && !rate.is_finite()
        {
            return Err(Error::malformed("a movie activation /Rate must be finite"));
        }
        if let Some(volume) = self.volume {
            if !volume.is_finite() {
                return Err(Error::malformed(
                    "a movie activation /Volume must be finite",
                ));
            }
            if !(-1.0..=1.0).contains(&volume) {
                return Err(Error::malformed(
                    "a movie activation /Volume must be in -1.0 to 1.0",
                ));
            }
        }
        if let Some(scale) = self.fw_scale
            && (scale.numerator <= 0 || scale.denominator <= 0)
        {
            return Err(Error::malformed(
                "a movie activation /FWScale must be a pair of positive integers",
            ));
        }
        if let Some(position) = self.fw_position {
            let in_range = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
            if !in_range(position.horizontal) || !in_range(position.vertical) {
                return Err(Error::malformed(
                    "a movie activation /FWPosition must be in 0.0 to 1.0",
                ));
            }
        }
        Ok(())
    }
}

pub(crate) fn validate_time(time: MovieTime, what: &'static str) -> Result<()> {
    match time {
        MovieTime::Value(value) => {
            if value < 0 {
                return Err(Error::malformed(what));
            }
        }
        MovieTime::Scaled { value, timescale } => {
            if value < 0 {
                return Err(Error::malformed(what));
            }
            if timescale <= 0 {
                return Err(Error::malformed(
                    "a movie activation time scale must be a positive integer",
                ));
            }
        }
    }
    Ok(())
}

impl Document {
    /// The `/Movie` annotations' `/A` activation dictionaries on a page, in
    /// `/Annots` order (§13.4, Tables 306 and 307).
    ///
    /// Every `/Annots` entry contributes one item: `Some` when the entry
    /// resolves to an annotation dictionary with `/Subtype /Movie` and an `/A`
    /// activation dictionary, and `None` otherwise (including a movie
    /// annotation without `/A` or with a boolean `/A`, which Table 189 defines
    /// as enabling or disabling the annotation). Malformed entries, a non-boolean
    /// non-dictionary `/A`, and out-of-range or wrongly typed activation entries
    /// are refused.
    pub fn page_annotation_movie_activations(
        &self,
        index: usize,
    ) -> Result<Vec<Option<MovieActivation>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.movie_activation_of(entry)?);
        }
        Ok(out)
    }

    fn movie_activation_of(&self, entry: &Object) -> Result<Option<MovieActivation>> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
            return Ok(None);
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?,
            None => None,
        };
        let Some(Object::Name(name)) = subtype else {
            return Ok(None);
        };
        if name.as_slice() != b"Movie" {
            return Ok(None);
        }
        if dict.entries().len() > MOVIE_ACTIVATION_MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Movie annotation dictionary's entries",
                limit: MOVIE_ACTIVATION_MAX_ENTRIES,
            });
        }
        let Some(activation_value) = dict.get(b"A") else {
            return Ok(None);
        };
        let activation = match self.resolve_shallow(Some(activation_value))? {
            None | Some(Object::Null) | Some(Object::Boolean(_)) => return Ok(None),
            Some(Object::Dictionary(activation)) => activation,
            Some(_) => {
                return Err(Error::malformed(
                    "a /Movie annotation /A must be an activation dictionary",
                ));
            }
        };
        if activation.entries().len() > MOVIE_ACTIVATION_MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a movie activation dictionary's entries",
                limit: MOVIE_ACTIVATION_MAX_ENTRIES,
            });
        }
        self.parse_activation(&activation).map(Some)
    }

    fn activation_entry(&self, dict: &Dictionary, key: &[u8]) -> Result<Option<Object>> {
        let Some(value) = dict.get(key) else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => Ok(None),
            Some(value) => Ok(Some(value)),
        }
    }

    fn parse_activation(&self, dict: &Dictionary) -> Result<MovieActivation> {
        let start = match self.activation_entry(dict, b"Start")? {
            Some(value) => Some(parse_time(
                self,
                &value,
                "a movie activation /Start must be a non-negative time",
            )?),
            None => None,
        };
        let duration = match self.activation_entry(dict, b"Duration")? {
            Some(value) => Some(parse_time(
                self,
                &value,
                "a movie activation /Duration must be a non-negative time",
            )?),
            None => None,
        };
        let rate = match self.activation_entry(dict, b"Rate")? {
            Some(value) => Some(parse_number(
                &value,
                "a movie activation /Rate must be a number",
            )?),
            None => None,
        };
        let volume = match self.activation_entry(dict, b"Volume")? {
            Some(value) => {
                let volume = parse_number(&value, "a movie activation /Volume must be a number")?;
                if !(-1.0..=1.0).contains(&volume) {
                    return Err(Error::malformed(
                        "a movie activation /Volume must be in -1.0 to 1.0",
                    ));
                }
                Some(volume)
            }
            None => None,
        };
        let show_controls = match self.activation_entry(dict, b"ShowControls")? {
            Some(value) => Some(parse_boolean(
                &value,
                "a movie activation /ShowControls must be a boolean",
            )?),
            None => None,
        };
        let mode = match self.activation_entry(dict, b"Mode")? {
            Some(value) => Some(parse_mode(&value)?),
            None => None,
        };
        let synchronous = match self.activation_entry(dict, b"Synchronous")? {
            Some(value) => Some(parse_boolean(
                &value,
                "a movie activation /Synchronous must be a boolean",
            )?),
            None => None,
        };
        let fw_scale = match self.activation_entry(dict, b"FWScale")? {
            Some(value) => Some(parse_scale(self, &value)?),
            None => None,
        };
        let fw_position = match self.activation_entry(dict, b"FWPosition")? {
            Some(value) => Some(parse_position(self, &value)?),
            None => None,
        };
        Ok(MovieActivation {
            start,
            duration,
            rate,
            volume,
            show_controls,
            mode,
            synchronous,
            fw_scale,
            fw_position,
        })
    }
}
