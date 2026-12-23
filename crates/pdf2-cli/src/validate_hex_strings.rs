//! PDF/A hexadecimal string syntax clauses (ISO 19005-1/2/3 §6.1.6; ISO
//! 19005-4 §6.1.5).
//!
//! A string written in hexadecimal form (`<...>`) shall contain an even number
//! of non-whitespace hexadecimal digits, each in `0`–`9`, `A`–`F` or `a`–`f`.
//! The library lexer pads odd strings and rejects other bytes when an object is
//! parsed, so the profile check scans the file syntax directly, skipping
//! stream payloads, comments and literal strings.

use pdf2::{Dictionary, Document, Object, ObjectId};

use crate::validate::Finding;

/// Most hex-string findings one validation reports.
const MAX_FINDINGS: usize = 32;

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.1.5" } else { "6.1.6" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

/// The raw byte ranges of every parsed stream payload, so the syntax scan can
/// skip binary data that is not PDF object syntax.
fn stream_ranges(document: &Document) -> Vec<(usize, usize)> {
    let data = document.base_bytes();
    let mut ranges = Vec::new();
    for (number, entry) in document.xref().iter() {
        let pdf2::XrefEntry::InUse { generation, .. } = entry else {
            continue;
        };
        if *number < 1 {
            continue;
        }
        let Some(start) = document.stream_payload_offset(*number) else {
            continue;
        };
        let length = document
            .get_object(ObjectId::new(*number, *generation))
            .ok()
            .and_then(|object| match object {
                Object::Stream(stream) => Some(stream),
                _ => None,
            })
            .and_then(|stream| {
                let dict: Dictionary = stream.dict().clone();
                let value = dict.get(b"Length").cloned()?;
                match resolve(document, &value)? {
                    Object::Integer(length) if length >= 0 => usize::try_from(length).ok(),
                    _ => None,
                }
            })
            .unwrap_or_else(|| {
                data[start.min(data.len())..]
                    .windows(b"endstream".len())
                    .position(|window| window == b"endstream")
                    .unwrap_or(data.len().saturating_sub(start))
            });
        let end = start.saturating_add(length).min(data.len());
        if end > start {
            ranges.push((start, end));
        }
    }
    ranges.sort_unstable();
    ranges
}

fn is_hex_digit(byte: u8) -> bool {
    byte.is_ascii_hexdigit()
}

fn is_pdf_whitespace(byte: u8) -> bool {
    matches!(byte, 0 | 9 | 10 | 12 | 13 | 32)
}

/// Skip a literal string starting at its opening `(`; returns the index just
/// past the closing `)` or `None` at end of input.
fn skip_literal(data: &[u8], mut index: usize) -> Option<usize> {
    index += 1;
    let mut depth = 1_usize;
    while index < data.len() {
        match data[index] {
            b'\\' => index = index.saturating_add(2),
            b'(' => {
                depth += 1;
                index += 1;
            }
            b')' => {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => index += 1,
        }
    }
    None
}

/// Run the hexadecimal string clause for the PDF/A part named by `part`.
pub(crate) fn hex_string_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let data = document.base_bytes();
    let ranges = stream_ranges(document);
    let mut range_index = 0_usize;
    let mut findings = Vec::new();
    let mut index = 0_usize;
    while index < data.len() && findings.len() < MAX_FINDINGS {
        while range_index < ranges.len() && ranges[range_index].1 <= index {
            range_index += 1;
        }
        if range_index < ranges.len() && ranges[range_index].0 <= index {
            index = ranges[range_index].1;
            continue;
        }
        match data[index] {
            b'%' => {
                while index < data.len() && !matches!(data[index], b'\n' | b'\r') {
                    index += 1;
                }
            }
            b'(' => match skip_literal(data, index) {
                Some(next) => index = next,
                None => break,
            },
            b'<' => {
                if data.get(index + 1) == Some(&b'<') {
                    index += 2;
                    continue;
                }
                let start = index + 1;
                let Some(relative) = data[start..].iter().position(|&byte| byte == b'>') else {
                    break;
                };
                let body = &data[start..start + relative];
                let mut digits = 0_usize;
                let mut invalid = None;
                for &byte in body {
                    if is_pdf_whitespace(byte) {
                        continue;
                    }
                    if is_hex_digit(byte) {
                        digits += 1;
                    } else if invalid.is_none() {
                        invalid = Some(byte);
                    }
                }
                if let Some(byte) = invalid {
                    findings.push(Finding {
                        check: "pdfa-hex-string",
                        clause: clause(part),
                        detail: format!(
                            "the {} hex string at offset {start} contains byte 0x{byte:02X}, which is outside 0-9, A-F or a-f",
                            label(part)
                        ),
                    });
                }
                if digits % 2 == 1 {
                    findings.push(Finding {
                        check: "pdfa-hex-string",
                        clause: clause(part),
                        detail: format!(
                            "the {} hex string at offset {start} has an odd number of non-whitespace digits ({digits})",
                            label(part)
                        ),
                    });
                }
                index = start + relative + 1;
            }
            _ => index += 1,
        }
    }
    findings
}
