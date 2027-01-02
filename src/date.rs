//! PDF dates (7.9.4): `D:YYYYMMDDHHmmSSOHH'mm'`.
//!
//! The fields after the year are optional and default to the start of the
//! period; `O` is `Z` for UTC, `+`/`-` for an offset from UTC, or absent for
//! local time.

use alloc::format;
use alloc::string::String;

use crate::error::{Error, Result};

/// A parsed PDF date (§7.9.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfDate {
    /// Four-digit year.
    pub year: u16,
    /// Month, 1–12.
    pub month: u8,
    /// Day, 1–31.
    pub day: u8,
    /// Hour, 0–23.
    pub hour: u8,
    /// Minute, 0–59.
    pub minute: u8,
    /// Second, 0–59.
    pub second: u8,
    /// Offset from UTC in minutes, `Some(0)` for `Z`, `None` for local time.
    pub offset_minutes: Option<i16>,
}

impl PdfDate {
    /// Parse a PDF date string, with or without its `D:` prefix.
    pub fn parse(text: &str) -> Result<Self> {
        let malformed = || Error::Malformed {
            what: "a PDF date string",
            offset: None,
        };
        let text = text.strip_prefix("D:").unwrap_or(text);
        let bytes = text.as_bytes();
        if bytes.len() < 4 || !bytes[..4].iter().all(u8::is_ascii_digit) {
            return Err(malformed());
        }
        let year = parse_part(&bytes[..4]).ok_or_else(malformed)?;
        let mut rest = &bytes[4..];
        let mut next = |default: u8| -> Result<u8> {
            if rest.len() >= 2 && rest[..2].iter().all(u8::is_ascii_digit) {
                let value = parse_part(&rest[..2]).ok_or_else(malformed)?;
                rest = &rest[2..];
                Ok(value as u8)
            } else {
                Ok(default)
            }
        };
        let month = next(1)?;
        let day = next(1)?;
        let hour = next(0)?;
        let minute = next(0)?;
        let second = next(0)?;
        if !(1..=12).contains(&month)
            || day < 1
            || day > days_in_month(year, month)
            || hour > 23
            || minute > 59
            || second > 59
            || year > 9999
        {
            return Err(malformed());
        }
        let offset_minutes = match rest.first() {
            None => None,
            Some(b'Z') | Some(b'z') => {
                rest = &rest[1..];
                Some(0)
            }
            Some(b'+') | Some(b'-') => {
                let sign = if rest[0] == b'-' { -1_i16 } else { 1_i16 };
                rest = &rest[1..];
                let offset_hours =
                    parse_part(rest.get(..2).ok_or_else(malformed)?).ok_or_else(malformed)? as i16;
                rest = &rest[2..];
                if rest.first() == Some(&b'\'') {
                    rest = &rest[1..];
                }
                let mut offset_minutes_part = 0_i16;
                if rest.len() >= 2 && rest[..2].iter().all(u8::is_ascii_digit) {
                    offset_minutes_part = parse_part(&rest[..2]).ok_or_else(malformed)? as i16;
                    rest = &rest[2..];
                }
                if rest.first() == Some(&b'\'') {
                    rest = &rest[1..];
                }
                if offset_hours > 23 || offset_minutes_part > 59 {
                    return Err(malformed());
                }
                Some(sign * (offset_hours * 60 + offset_minutes_part))
            }
            Some(_) => return Err(malformed()),
        };
        if !rest.is_empty() {
            return Err(malformed());
        }
        Ok(Self {
            year: year as u16,
            month,
            day,
            hour,
            minute,
            second,
            offset_minutes,
        })
    }

    /// Format as a PDF date string with the `D:` prefix.
    pub fn format(&self) -> String {
        let mut out = format!(
            "D:{:04}{:02}{:02}{:02}{:02}{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        );
        match self.offset_minutes {
            None => {}
            Some(0) => out.push('Z'),
            Some(offset) => {
                let sign = if offset < 0 { '-' } else { '+' };
                let absolute = offset.unsigned_abs();
                out.push_str(&format!("{sign}{:02}'{:02}'", absolute / 60, absolute % 60));
            }
        }
        out
    }
}

fn days_in_month(year: u32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if leap { 29 } else { 28 }
        }
        _ => 31,
    }
}

fn parse_part(bytes: &[u8]) -> Option<u32> {
    let mut value = 0_u32;
    for byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value
            .checked_mul(10)?
            .checked_add(u32::from(*byte - b'0'))?;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::PdfDate;

    #[test]
    fn parses_full_utc_and_offset_dates() {
        let utc = PdfDate::parse("D:20261215103000Z").expect("utc");
        assert_eq!((utc.year, utc.month, utc.day, utc.hour), (2026, 12, 15, 10));
        assert_eq!(utc.offset_minutes, Some(0));
        let plus = PdfDate::parse("D:20261215103000+02'30'").expect("offset");
        assert_eq!(plus.offset_minutes, Some(150));
        assert_eq!(plus.format(), "D:20261215103000+02'30'");
    }

    #[test]
    fn optional_fields_default_and_round_trip() {
        let date = PdfDate::parse("20261215103000Z").expect("no prefix");
        assert_eq!(date.format(), "D:20261215103000Z");
        let partial = PdfDate::parse("D:2026").expect("year only");
        assert_eq!(
            (
                partial.month,
                partial.day,
                partial.hour,
                partial.offset_minutes
            ),
            (1, 1, 0, None)
        );
        assert_eq!(partial.format(), "D:20260101000000");
    }

    #[test]
    fn malformed_dates_are_refused() {
        for bad in [
            "",
            "D:20",
            "D:20261301",
            "D:20260132",
            "D:20260101250000",
            "D:20260101X",
            "D:20260230",
            "D:20260431",
            "D:20230229",
        ] {
            assert!(PdfDate::parse(bad).is_err(), "{bad}");
        }
        assert!(PdfDate::parse("D:20240229").is_ok());
        assert!(PdfDate::parse("D:20000229").is_ok());
    }

    #[test]
    fn short_timezone_offsets_and_lowercase_z_are_accepted() {
        let plus = PdfDate::parse("D:20261215100000+02").expect("hour offset");
        assert_eq!(plus.offset_minutes, Some(120));
        let lower = PdfDate::parse("D:20261215100000z").expect("lowercase z");
        assert_eq!(lower.offset_minutes, Some(0));
    }
}
