//! PDF/A file-syntax clauses: cross-reference table formatting (ISO 19005-2/3
//! §6.1.4), indirect object spacing and end-of-line markers (§6.1.9 for
//! PDF/A-2/3, §6.1.8 for PDF/A-1/4), and stream keyword/endstream EOL markers
//! (§6.1.7.1 for PDF/A-2/3, §6.1.7 for PDF/A-1, §6.1.6.1 for PDF/A-4).
//!
//! The library parser tolerates these variations so real files still open;
//! the profile check scans the raw file syntax, skipping stream payloads,
//! comments, literal and hexadecimal strings.

use pdf2::lexer::{is_regular, is_whitespace};
use pdf2::{Document, Object, ObjectId};

use crate::validate::Finding;

const MAX_FINDINGS: usize = 32;
const MAX_KEYWORDS: usize = 4096;

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn indirect_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" | b"4" => "6.1.8",
        _ => "6.1.9",
    }
}

fn stream_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.1.7",
        b"2" | b"3" => "6.1.7.1",
        _ => "6.1.6.1",
    }
}

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn push(findings: &mut Vec<Finding>, check: &'static str, clause: &'static str, detail: String) {
    if findings.len() < MAX_FINDINGS {
        findings.push(Finding {
            check,
            clause,
            detail,
        });
    }
}

/// The raw byte ranges of every parsed stream payload, skipping binary data
/// that is not PDF object syntax.
fn parsed_streams(document: &Document) -> Vec<(usize, usize)> {
    let data = document.base_bytes();
    let mut ranges = Vec::new();
    for (number, entry) in document.xref().iter() {
        let pdf2::XrefEntry::InUse { generation, .. } = entry else {
            continue;
        };
        if *number < 1 {
            continue;
        }
        let Ok(Object::Stream(stream)) = document.get_object(ObjectId::new(*number, *generation))
        else {
            continue;
        };
        let Some(start) = document.stream_payload_offset(*number) else {
            continue;
        };
        let length = stream
            .dict()
            .get(b"Length")
            .cloned()
            .and_then(|value| resolve(document, &value))
            .and_then(|value| match value {
                Object::Integer(length) if length >= 0 => usize::try_from(length).ok(),
                _ => None,
            })
            .unwrap_or_else(|| {
                data[start.min(data.len())..]
                    .windows(b"endstream".len())
                    .position(|window| window == b"endstream")
                    .unwrap_or(data.len().saturating_sub(start))
            });
        let end = start.saturating_add(length).min(data.len());
        ranges.push((start.min(data.len()), end.max(start.min(data.len()))));
    }
    ranges.sort_unstable();
    ranges
}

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

/// Positions of a keyword outside stream payloads, comments and strings.
fn keyword_positions(data: &[u8], needle: &[u8], ranges: &[(usize, usize)]) -> Vec<usize> {
    let mut positions = Vec::new();
    let mut range_index = 0_usize;
    let mut index = 0_usize;
    while index + needle.len() <= data.len() && positions.len() < MAX_KEYWORDS {
        while range_index < ranges.len() && ranges[range_index].1 <= index {
            range_index += 1;
        }
        if range_index < ranges.len() && ranges[range_index].0 <= index {
            index = ranges[range_index].1.max(index + 1);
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
                } else {
                    let Some(relative) = data[index + 1..].iter().position(|&byte| byte == b'>')
                    else {
                        break;
                    };
                    index += relative + 2;
                }
            }
            _ => {
                if &data[index..index + needle.len()] == needle
                    && (index == 0 || (!is_regular(data[index - 1]) && data[index - 1] != b'/'))
                    && (index + needle.len() == data.len()
                        || !is_regular(data[index + needle.len()]))
                {
                    positions.push(index);
                    index += needle.len();
                    continue;
                }
                index += 1;
            }
        }
    }
    positions
}

/// §6.1.4: the `xref` keyword is followed by a single EOL marker, with no
/// extra whitespace before it and no second EOL before the subsection header.
pub(crate) fn xref_format_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let data = document.base_bytes();
    let ranges = parsed_streams(document);
    let mut findings = Vec::new();
    for position in keyword_positions(data, b"xref", &ranges) {
        let after = position + 4;
        match data.get(after) {
            Some(b' ' | b'\t') => push(
                &mut findings,
                "pdfa-xref-format",
                "6.1.4",
                format!(
                    "the {} xref keyword at offset {position} is followed by whitespace before its end-of-line marker",
                    label(part)
                ),
            ),
            Some(b'\n') => {
                if matches!(data.get(after + 1), Some(b'\n' | b'\r')) {
                    push(
                        &mut findings,
                        "pdfa-xref-format",
                        "6.1.4",
                        format!(
                            "the {} xref keyword at offset {position} and the following subsection header are separated by more than one end-of-line marker",
                            label(part)
                        ),
                    );
                }
            }
            Some(b'\r') => {
                let next = if data.get(after + 1) == Some(&b'\n') {
                    after + 2
                } else {
                    after + 1
                };
                if matches!(data.get(next), Some(b'\n' | b'\r')) {
                    push(
                        &mut findings,
                        "pdfa-xref-format",
                        "6.1.4",
                        format!(
                            "the {} xref keyword at offset {position} and the following subsection header are separated by more than one end-of-line marker",
                            label(part)
                        ),
                    );
                }
            }
            _ => push(
                &mut findings,
                "pdfa-xref-format",
                "6.1.4",
                format!(
                    "the {} xref keyword at offset {position} is not followed by an end-of-line marker",
                    label(part)
                ),
            ),
        }
    }
    findings
}

/// Indentation and EOL markers on indirect objects: the object number is
/// preceded by an EOL, a single whitespace byte separates number/generation
/// and generation/`obj`, `obj` is followed by an EOL, and `endobj` is both
/// preceded and followed by an EOL.
pub(crate) fn indirect_object_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let data = document.base_bytes();
    let ranges = parsed_streams(document);
    let endobjs = keyword_positions(data, b"endobj", &ranges);
    let mut findings = Vec::new();
    let clause = indirect_clause(part);
    for (number, entry) in document.xref().iter() {
        let pdf2::XrefEntry::InUse { offset, .. } = entry else {
            continue;
        };
        if *number < 1 || *offset >= data.len() {
            continue;
        }
        let offset = *offset;
        if offset > 0 && !matches!(data[offset - 1], b'\n' | b'\r') {
            push(
                &mut findings,
                "pdfa-indirect-object",
                clause,
                format!(
                    "the {} object number {number} at offset {offset} is not preceded by an end-of-line marker",
                    label(part)
                ),
            );
        }
        let mut index = offset;
        while index < data.len() && data[index].is_ascii_digit() {
            index += 1;
        }
        let ws1_start = index;
        while index < data.len() && is_whitespace(data[index]) {
            index += 1;
        }
        if index - ws1_start != 1 {
            push(
                &mut findings,
                "pdfa-indirect-object",
                clause,
                format!(
                    "the {} object number {number} and generation number are not separated by a single white-space character",
                    label(part)
                ),
            );
        }
        while index < data.len() && data[index].is_ascii_digit() {
            index += 1;
        }
        let ws2_start = index;
        while index < data.len() && is_whitespace(data[index]) {
            index += 1;
        }
        if index - ws2_start != 1 {
            push(
                &mut findings,
                "pdfa-indirect-object",
                clause,
                format!(
                    "the {} generation number and obj keyword of object {number} are not separated by a single white-space character",
                    label(part)
                ),
            );
        }
        if data.get(index..index + 3) != Some(b"obj") {
            continue;
        }
        index += 3;
        if index < data.len() && !matches!(data[index], b'\n' | b'\r') {
            push(
                &mut findings,
                "pdfa-indirect-object",
                clause,
                format!(
                    "the {} obj keyword of object {number} is not followed by an end-of-line marker",
                    label(part)
                ),
            );
        }
        let end = match endobjs.partition_point(|position| *position < index) {
            index if index < endobjs.len() => endobjs[index],
            _ => continue,
        };
        if end == 0 || !matches!(data[end - 1], b'\n' | b'\r') {
            push(
                &mut findings,
                "pdfa-indirect-object",
                clause,
                format!(
                    "the {} endobj keyword of object {number} is not preceded by an end-of-line marker",
                    label(part)
                ),
            );
        }
        let after = end + 6;
        if after < data.len() && !matches!(data[after], b'\n' | b'\r') {
            push(
                &mut findings,
                "pdfa-indirect-object",
                clause,
                format!(
                    "the {} endobj keyword of object {number} is not followed by an end-of-line marker",
                    label(part)
                ),
            );
        }
    }
    findings
}

/// §6.1.7.1: the `stream` keyword is followed by CRLF or LF (not CR alone and
/// no extra whitespace), and `endstream` is preceded by an EOL marker.
pub(crate) fn stream_syntax_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let data = document.base_bytes();
    let ranges = parsed_streams(document);
    let mut findings = Vec::new();
    let clause = stream_clause(part);
    for position in keyword_positions(data, b"stream", &ranges) {
        let after = position + 6;
        match data.get(after) {
            Some(b'\n') => {}
            Some(b'\r') => {
                if data.get(after + 1) != Some(&b'\n') {
                    push(
                        &mut findings,
                        "pdfa-stream-syntax",
                        clause,
                        format!(
                            "the {} stream keyword at offset {position} is followed by a CARRIAGE RETURN (0Dh) alone; PDF/A requires CRLF or LF",
                            label(part)
                        ),
                    );
                }
            }
            Some(b' ' | b'\t') => {
                let mut next = after;
                while next < data.len() && matches!(data[next], b' ' | b'\t') {
                    next += 1;
                }
                if matches!(data.get(next), Some(b'\n' | b'\r')) {
                    push(
                        &mut findings,
                        "pdfa-stream-syntax",
                        clause,
                        format!(
                            "the {} stream keyword at offset {position} has a whitespace character before the end-of-line marker",
                            label(part)
                        ),
                    );
                } else {
                    push(
                        &mut findings,
                        "pdfa-stream-syntax",
                        clause,
                        format!(
                            "the {} stream keyword at offset {position} is not followed by an end-of-line marker",
                            label(part)
                        ),
                    );
                }
            }
            _ => push(
                &mut findings,
                "pdfa-stream-syntax",
                clause,
                format!(
                    "the {} stream keyword at offset {position} is not followed by an end-of-line marker",
                    label(part)
                ),
            ),
        }
    }
    for (start, end) in &ranges {
        let tail_end = data.len().min(end.saturating_add(16));
        let Some(relative) = data[*end..tail_end]
            .windows(b"endstream".len())
            .position(|window| window == b"endstream")
        else {
            continue;
        };
        let endstream = end + relative;
        if endstream == 0 || !matches!(data[endstream - 1], b'\n' | b'\r') {
            push(
                &mut findings,
                "pdfa-stream-syntax",
                clause,
                format!(
                    "the {} endstream keyword at offset {endstream} (stream payload at {start}) is not preceded by an end-of-line marker",
                    label(part)
                ),
            );
        }
    }
    findings
}
