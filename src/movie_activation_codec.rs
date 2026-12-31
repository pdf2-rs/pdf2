//! Parsing and encoding helpers for movie activation dictionaries (§13.4).

use crate::document::ObjectSource;
use crate::error::{Error, Result};
use crate::movie_activation::{
    MovieActivation, MovieMode, MovieScale, MovieTime, MovieWindowPosition, validate_time,
};
use crate::object::{Dictionary, Object};

pub(crate) fn parse_number(value: &Object, what: &'static str) -> Result<f64> {
    let number = match value {
        Object::Integer(value) => *value as f64,
        Object::Real(value) => *value,
        _ => return Err(Error::malformed(what)),
    };
    if number.is_finite() {
        Ok(number)
    } else {
        Err(Error::malformed(what))
    }
}

pub(crate) fn parse_boolean(value: &Object, what: &'static str) -> Result<bool> {
    match value {
        Object::Boolean(value) => Ok(*value),
        _ => Err(Error::malformed(what)),
    }
}

fn decode_time_bytes(bytes: &[u8], what: &'static str) -> Result<i64> {
    let bytes: [u8; 8] = bytes.try_into().map_err(|_| Error::malformed(what))?;
    let value = i64::from_be_bytes(bytes);
    if value < 0 {
        Err(Error::malformed(what))
    } else {
        Ok(value)
    }
}

fn resolve_array_entry<S: ObjectSource + ?Sized>(
    source: &S,
    item: &Object,
    what: &'static str,
) -> Result<Object> {
    source
        .resolve_shallow(Some(item))?
        .ok_or_else(|| Error::malformed(what))
}

pub(crate) fn parse_time<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<MovieTime> {
    match value {
        Object::Integer(value) => {
            if *value < 0 {
                return Err(Error::malformed(what));
            }
            Ok(MovieTime::Value(*value))
        }
        Object::String(string) => {
            let value = decode_time_bytes(string.as_bytes(), what)?;
            Ok(MovieTime::Value(value))
        }
        Object::Array(items) => {
            if items.len() != 2 {
                return Err(Error::malformed(what));
            }
            let value = match resolve_array_entry(source, &items[0], what)? {
                Object::Integer(value) => value,
                Object::String(string) => decode_time_bytes(string.as_bytes(), what)?,
                _ => return Err(Error::malformed(what)),
            };
            let Object::Integer(timescale) = resolve_array_entry(source, &items[1], what)? else {
                return Err(Error::malformed(what));
            };
            let time = MovieTime::Scaled { value, timescale };
            validate_time(time, what)?;
            Ok(time)
        }
        _ => Err(Error::malformed(what)),
    }
}

pub(crate) fn parse_mode(value: &Object) -> Result<MovieMode> {
    let Object::Name(name) = value else {
        return Err(Error::malformed("a movie activation /Mode must be a name"));
    };
    MovieMode::from_name(name)
        .ok_or_else(|| Error::malformed("a movie activation /Mode is not a standard mode"))
}

pub(crate) fn parse_scale<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<MovieScale> {
    let Object::Array(items) = value else {
        return Err(Error::malformed(
            "a movie activation /FWScale must be an array",
        ));
    };
    let [first, second] = items.as_slice() else {
        return Err(Error::malformed(
            "a movie activation /FWScale must be a pair of integers",
        ));
    };
    let pair = "a movie activation /FWScale must be a pair of integers";
    let numerator = match resolve_array_entry(source, first, pair)? {
        Object::Integer(numerator) => numerator,
        _ => return Err(Error::malformed(pair)),
    };
    let denominator = match resolve_array_entry(source, second, pair)? {
        Object::Integer(denominator) => denominator,
        _ => return Err(Error::malformed(pair)),
    };
    if numerator <= 0 || denominator <= 0 {
        return Err(Error::malformed(
            "a movie activation /FWScale must be a pair of positive integers",
        ));
    }
    Ok(MovieScale {
        numerator,
        denominator,
    })
}

pub(crate) fn parse_position<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<MovieWindowPosition> {
    let Object::Array(items) = value else {
        return Err(Error::malformed(
            "a movie activation /FWPosition must be an array",
        ));
    };
    if items.len() != 2 {
        return Err(Error::malformed(
            "a movie activation /FWPosition must be a pair of numbers",
        ));
    }
    let pair = "a movie activation /FWPosition must be a pair of numbers";
    let horizontal = parse_number(&resolve_array_entry(source, &items[0], pair)?, pair)?;
    let vertical = parse_number(&resolve_array_entry(source, &items[1], pair)?, pair)?;
    let in_range = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
    if !in_range(horizontal) || !in_range(vertical) {
        return Err(Error::malformed(
            "a movie activation /FWPosition must be in 0.0 to 1.0",
        ));
    }
    Ok(MovieWindowPosition {
        horizontal,
        vertical,
    })
}

fn encode_time_value(value: i64) -> Object {
    match i32::try_from(value) {
        Ok(value) => Object::Integer(i64::from(value)),
        Err(_) => Object::hex_string(value.to_be_bytes()),
    }
}

fn encode_time(time: MovieTime) -> Object {
    match time {
        MovieTime::Value(value) => encode_time_value(value),
        MovieTime::Scaled { value, timescale } => Object::Array(alloc::vec![
            encode_time_value(value),
            Object::Integer(timescale),
        ]),
    }
}

/// Write a validated activation into an activation dictionary.
///
/// Present entries are inserted and absent entries are removed; unrelated keys
/// already in the dictionary are preserved.
pub(crate) fn write_activation_entries(
    activation: &MovieActivation,
    dict: &mut Dictionary,
) -> Result<()> {
    activation.validate()?;
    match activation.start {
        Some(time) => {
            dict.insert("Start", encode_time(time));
        }
        None => {
            dict.remove(b"Start");
        }
    }
    match activation.duration {
        Some(time) => {
            dict.insert("Duration", encode_time(time));
        }
        None => {
            dict.remove(b"Duration");
        }
    }
    match activation.rate {
        Some(rate) => {
            dict.insert("Rate", Object::Real(rate));
        }
        None => {
            dict.remove(b"Rate");
        }
    }
    match activation.volume {
        Some(volume) => {
            dict.insert("Volume", Object::Real(volume));
        }
        None => {
            dict.remove(b"Volume");
        }
    }
    match activation.show_controls {
        Some(value) => {
            dict.insert("ShowControls", Object::Boolean(value));
        }
        None => {
            dict.remove(b"ShowControls");
        }
    }
    match activation.mode {
        Some(mode) => {
            dict.insert("Mode", Object::name(mode.as_str()));
        }
        None => {
            dict.remove(b"Mode");
        }
    }
    match activation.synchronous {
        Some(value) => {
            dict.insert("Synchronous", Object::Boolean(value));
        }
        None => {
            dict.remove(b"Synchronous");
        }
    }
    match activation.fw_scale {
        Some(scale) => {
            dict.insert(
                "FWScale",
                Object::Array(alloc::vec![
                    Object::Integer(scale.numerator),
                    Object::Integer(scale.denominator),
                ]),
            );
        }
        None => {
            dict.remove(b"FWScale");
        }
    }
    match activation.fw_position {
        Some(position) => {
            dict.insert(
                "FWPosition",
                Object::Array(alloc::vec![
                    Object::Real(position.horizontal),
                    Object::Real(position.vertical),
                ]),
            );
        }
        None => {
            dict.remove(b"FWPosition");
        }
    }
    Ok(())
}
