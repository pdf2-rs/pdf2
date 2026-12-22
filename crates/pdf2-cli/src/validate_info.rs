//! PDF/A-1b `/Info`–XMP metadata consistency (`ISO 19005-1` §6.7.3).

use pdf2::{Document, Object};

use crate::validate::Finding;

/// The standard document-information dictionary keys PDF/A-1b allows.
const STANDARD_INFO_KEYS: &[&[u8]] = &[
    b"Title",
    b"Author",
    b"Subject",
    b"Keywords",
    b"Creator",
    b"Producer",
    b"CreationDate",
    b"ModDate",
    b"Trapped",
];

/// §6.7.3 (PDF/A-1b): the document information dictionary may contain only
/// the standard keys.
pub(crate) fn pdfa1b_info_keys(document: &Document) -> Vec<Finding> {
    let Some(entry) = document.trailer().get(b"Info").cloned() else {
        return Vec::new();
    };
    let resolved = match entry {
        Object::Reference(id) => document.get_object(id).ok(),
        other => Some(other),
    };
    let Some(Object::Dictionary(info)) = resolved else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (key, _) in info.iter() {
        if !STANDARD_INFO_KEYS.contains(&key) {
            let name = String::from_utf8_lossy(key);
            findings.push(Finding {
                check: "pdfa-info",
                clause: "6.7.3",
                detail: format!("/Info carries non-standard key /{name}, which PDF/A-1b forbids"),
            });
        }
    }
    findings
}

/// The five tuple components of one `/Info`–XMP comparison.
type FieldCheck<'a> = (&'a str, &'a str, Option<&'a str>, Option<&'a str>, bool);

/// §6.7.3 (PDF/A-1b): standard `/Info` fields that are present shall match
/// their analogous XMP properties (`Title` ↔ `dc:title`, `Author` ↔
/// `dc:creator`, `Subject` ↔ `dc:description`, `Keywords` ↔ `pdf:Keywords`,
/// `Creator` ↔ `xmp:CreatorTool`, `Producer` ↔ `pdf:Producer`,
/// `CreationDate` ↔ `xmp:CreateDate`, `ModDate` ↔ `xmp:ModifyDate`). Absent
/// `/Info` or absent `Info` fields produce no finding; a field present in
/// `/Info` with no matching XMP property does (the properties are not
/// equivalent). PDF/A-2, -3 and -4 do not carry this synchronization clause.
pub(crate) fn pdfa1b_info_sync(document: &Document) -> Vec<Finding> {
    let Ok(Some(info)) = document.info_fields() else {
        return Vec::new();
    };
    let Ok(Some(xmp)) = document.metadata_fields() else {
        return Vec::new();
    };
    let packet = document.metadata().ok().flatten();
    let xmp_keywords = packet
        .as_deref()
        .and_then(|packet| xmp_property(packet, b"pdf:Keywords"));
    let xmp_creator_tool = packet
        .as_deref()
        .and_then(|packet| xmp_property(packet, b"xmp:CreatorTool"));
    let checks: [FieldCheck<'_>; 8] = [
        (
            "Title",
            "dc:title",
            info.title.as_deref(),
            xmp.title.as_deref(),
            false,
        ),
        (
            "Author",
            "dc:creator",
            info.author.as_deref(),
            xmp.creator.as_deref(),
            false,
        ),
        (
            "Subject",
            "dc:description",
            info.subject.as_deref(),
            xmp.description.as_deref(),
            false,
        ),
        (
            "Keywords",
            "pdf:Keywords",
            info.keywords.as_deref(),
            xmp_keywords.as_deref(),
            false,
        ),
        (
            "Creator",
            "xmp:CreatorTool",
            info.creator.as_deref(),
            xmp_creator_tool.as_deref(),
            false,
        ),
        (
            "Producer",
            "pdf:Producer",
            info.producer.as_deref(),
            xmp.producer.as_deref(),
            false,
        ),
        (
            "CreationDate",
            "xmp:CreateDate",
            info.creation_date.as_deref(),
            xmp.creation_date.as_deref(),
            true,
        ),
        (
            "ModDate",
            "xmp:ModifyDate",
            info.modification_date.as_deref(),
            xmp.modification_date.as_deref(),
            true,
        ),
    ];
    let mut findings = Vec::new();
    for (info_name, xmp_name, info_value, xmp_value, is_date) in checks {
        let Some(info_value) = info_value else {
            continue;
        };
        let matches = match xmp_value {
            Some(xmp_value) if is_date => dates_equivalent(info_value, xmp_value),
            Some(xmp_value) => info_value == xmp_value,
            None => false,
        };
        if !matches {
            findings.push(Finding {
                check: "pdfa-info-sync",
                clause: "6.7.3",
                detail: match xmp_value {
                    Some(xmp_value) => format!(
                        "/Info /{info_name} reads `{info_value}` but XMP {xmp_name} reads `{xmp_value}`"
                    ),
                    None => format!(
                        "/Info /{info_name} reads `{info_value}` but the XMP packet has no {xmp_name}"
                    ),
                },
            });
        }
    }
    findings
}

/// Read simple XMP property `name` from an element `<name>value</name>` or an
/// attribute `name="value"` in `packet`. Values are trimmed and copied; the
/// packet is already bounded by the library metadata reader.
fn xmp_property(packet: &[u8], name: &[u8]) -> Option<String> {
    let mut index = 0;
    while index + name.len() <= packet.len() {
        if &packet[index..index + name.len()] == name {
            let before_ok = index == 0 || !is_name_byte(packet[index - 1]);
            let after = index + name.len();
            let next = packet.get(after).copied().unwrap_or(b' ');
            if before_ok && packet.get(index.wrapping_sub(1)) == Some(&b'<') {
                let mut end = after;
                while end < packet.len() && packet[end] != b'>' {
                    end += 1;
                }
                if end < packet.len() && !packet[after..=end].ends_with(b"/>") {
                    let content_start = end + 1;
                    let closing = find_subsequence(&packet[content_start..], name)?;
                    let name_start = content_start + closing;
                    // Ensure the match starts a `</name>` closing tag.
                    if name_start >= content_start + 2
                        && packet[name_start - 2..name_start] == *b"</"
                    {
                        let value = trim_ascii(&packet[content_start..name_start - 2]);
                        if !value.is_empty() {
                            return Some(String::from_utf8_lossy(value).into_owned());
                        }
                    }
                }
            } else if before_ok && (next == b'=' || next.is_ascii_whitespace()) {
                let mut cursor = after;
                while cursor < packet.len() && packet[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if packet.get(cursor) == Some(&b'=') {
                    cursor += 1;
                    while cursor < packet.len() && packet[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                    if let Some(quote @ (b'"' | b'\'')) = packet.get(cursor).copied() {
                        let value_start = cursor + 1;
                        if let Some(offset) =
                            packet[value_start..].iter().position(|byte| *byte == quote)
                        {
                            let value = trim_ascii(&packet[value_start..value_start + offset]);
                            if !value.is_empty() {
                                return Some(String::from_utf8_lossy(value).into_owned());
                            }
                        }
                    }
                }
            }
        }
        index += 1;
    }
    None
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_' | b'-' | b'.')
}

fn trim_ascii(mut bytes: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = bytes
        && first.is_ascii_whitespace()
    {
        bytes = rest;
    }
    while let [rest @ .., last] = bytes
        && last.is_ascii_whitespace()
    {
        bytes = rest;
    }
    bytes
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// A parsed XMP date in the ISO 8601 form XMP uses.
struct XmpDate {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    offset_minutes: Option<i16>,
}

fn parse_xmp_date(text: &str) -> Option<XmpDate> {
    let bytes = text.as_bytes();
    let number = |range: core::ops::Range<usize>| -> Option<u32> {
        let slice = bytes.get(range)?;
        if slice.is_empty() || !slice.iter().all(u8::is_ascii_digit) {
            return None;
        }
        core::str::from_utf8(slice).ok()?.parse().ok()
    };
    if bytes.len() < 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year = number(0..4)? as u16;
    let month = number(5..7)? as u8;
    let day = number(8..10)? as u8;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut rest = &bytes[10..];
    let (hour, minute, second) = if rest.is_empty() {
        (0, 0, 0)
    } else {
        if !matches!(rest[0], b'T' | b't' | b' ') {
            return None;
        }
        rest = &rest[1..];
        let digits = |slice: &[u8]| -> Option<u8> {
            if slice.len() != 2 || !slice.iter().all(u8::is_ascii_digit) {
                return None;
            }
            core::str::from_utf8(slice).ok()?.parse().ok()
        };
        let hour = digits(rest.get(..2)?)?;
        if rest.get(2) != Some(&b':') {
            return None;
        }
        let minute = digits(rest.get(3..5)?)?;
        rest = &rest[5..];
        let second = if rest.first() == Some(&b':') {
            let second = digits(rest.get(1..3)?)?;
            rest = &rest[3..];
            second
        } else {
            0
        };
        if rest.first() == Some(&b'.') {
            rest = &rest[1..];
            let mut end = 0;
            while rest.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if end == 0 {
                return None;
            }
            rest = &rest[end..];
        }
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        (hour, minute, second)
    };
    let offset_minutes = match rest.first() {
        None => None,
        Some(b'Z') | Some(b'z') if rest.len() == 1 => Some(0),
        Some(sign @ (b'+' | b'-')) => {
            let sign = if *sign == b'-' { -1_i16 } else { 1_i16 };
            rest = &rest[1..];
            let digits = |slice: &[u8]| -> Option<i16> {
                if slice.len() != 2 || !slice.iter().all(u8::is_ascii_digit) {
                    return None;
                }
                core::str::from_utf8(slice).ok()?.parse().ok()
            };
            let hours = digits(rest.get(..2)?)?;
            rest = &rest[2..];
            if rest.first() == Some(&b':') {
                rest = &rest[1..];
            }
            let minutes = digits(rest.get(..2)?)?;
            if rest.len() != 2 || hours > 23 || minutes > 59 {
                return None;
            }
            Some(sign * (hours * 60 + minutes))
        }
        _ => return None,
    };
    Some(XmpDate {
        year,
        month,
        day,
        hour,
        minute,
        second,
        offset_minutes,
    })
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn instant_seconds(
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    offset_minutes: i16,
) -> i64 {
    days_from_civil(i64::from(year), i64::from(month), i64::from(day)) * 86_400
        + i64::from(hour) * 3_600
        + i64::from(minute) * 60
        + i64::from(second)
        - i64::from(offset_minutes) * 60
}

/// Whether a PDF `/Info` date string and an XMP date string name the same
/// instant. If either side carries no timezone offset, the local fields are
/// compared; if both do, the instants are compared in UTC.
fn dates_equivalent(pdf_text: &str, xmp_text: &str) -> bool {
    let Ok(pdf_date) = pdf2::PdfDate::parse(pdf_text) else {
        return false;
    };
    let Some(xmp_date) = parse_xmp_date(xmp_text) else {
        return false;
    };
    match (pdf_date.offset_minutes, xmp_date.offset_minutes) {
        (Some(pdf_offset), Some(xmp_offset)) => {
            instant_seconds(
                pdf_date.year,
                pdf_date.month,
                pdf_date.day,
                pdf_date.hour,
                pdf_date.minute,
                pdf_date.second,
                pdf_offset,
            ) == instant_seconds(
                xmp_date.year,
                xmp_date.month,
                xmp_date.day,
                xmp_date.hour,
                xmp_date.minute,
                xmp_date.second,
                xmp_offset,
            )
        }
        // Without both offsets the same instant cannot be computed, so the
        // local fields are the only comparison available.
        _ => {
            pdf_date.year == xmp_date.year
                && pdf_date.month == xmp_date.month
                && pdf_date.day == xmp_date.day
                && pdf_date.hour == xmp_date.hour
                && pdf_date.minute == xmp_date.minute
                && pdf_date.second == xmp_date.second
        }
    }
}
