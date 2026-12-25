//! Bounded preservation of unmodelled XMP properties during structured edits.
//!
//! The existing packet is kept as XML source, not rebuilt through a schema. Only
//! modeled properties that are direct children or attributes of `rdf:Description`
//! are removed; a fresh canonical description carries their replacement values.
//! Everything else is copied byte-for-byte. DTDs, invalid UTF-8, excessive
//! nesting and malformed XML are refused rather than risking data loss.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::metadata::{self, MAX_XMP_BYTES, MetadataExtras, MetadataFields};

const MAX_DEPTH: usize = 128;
const MAX_ELEMENTS: usize = 16_384;
const MAX_ATTRIBUTES: usize = 256;

/// Replace modeled values while retaining all other source markup.
pub(crate) fn render(
    fields: &MetadataFields,
    extras: &MetadataExtras,
    existing: &[u8],
) -> Result<Vec<u8>> {
    if existing.len() > MAX_XMP_BYTES {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: MAX_XMP_BYTES,
        });
    }
    let text = core::str::from_utf8(existing).map_err(|_| malformed())?;
    let (part, conformance) = metadata::pdfa_identification(existing);
    let canonical = metadata::render(fields, extras, part.as_deref(), conformance.as_deref())?;
    let canonical = core::str::from_utf8(&canonical).map_err(|_| malformed())?;
    let description = canonical_description(canonical)?;
    let edits = preservation_edits(text, description)?;
    let output = apply(text, edits)?;
    if output.len() > MAX_XMP_BYTES {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: MAX_XMP_BYTES,
        });
    }
    Ok(output)
}

fn malformed() -> Error {
    Error::malformed("XMP XML")
}

fn canonical_description(packet: &str) -> Result<&str> {
    let start = packet.find("<rdf:Description").ok_or_else(malformed)?;
    let close = "</rdf:Description>";
    let end = packet[start..]
        .find(close)
        .map(|offset| start + offset + close.len())
        .ok_or_else(malformed)?;
    Ok(&packet[start..end])
}

#[derive(Clone, Copy)]
struct Attribute<'a> {
    name: &'a str,
    start: usize,
    end: usize,
}

struct Tag<'a> {
    name: &'a str,
    end: usize,
    slash: Option<usize>,
    attributes: Vec<Attribute<'a>>,
}

struct Frame<'a> {
    name: &'a str,
    start: usize,
    remove: bool,
    hidden: bool,
}

struct Edit {
    start: usize,
    end: usize,
    replacement: Option<String>,
}

impl Edit {
    fn remove(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            replacement: None,
        }
    }

    fn insert(at: usize, replacement: String) -> Self {
        Self {
            start: at,
            end: at,
            replacement: Some(replacement),
        }
    }
}

fn preservation_edits(text: &str, canonical: &str) -> Result<Vec<Edit>> {
    let mut edits = Vec::new();
    let mut stack: Vec<Frame<'_>> = Vec::new();
    let mut position = 0;
    let mut roots = 0;
    let mut elements = 0;
    let mut inserted = false;

    while position < text.len() {
        let Some(relative) = text[position..].find('<') else {
            let rest = &text[position..];
            outside_text(rest, position == 0 && roots == 0)?;
            position = text.len();
            break;
        };
        let start = position + relative;
        let content = &text[position..start];
        if stack.is_empty() {
            outside_text(content, position == 0 && roots == 0)?;
        } else {
            text_content(content)?;
        }

        let rest = &text[start..];
        if rest.starts_with("<!--") {
            position = after(text, start + 4, "-->")?;
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            if stack.is_empty() {
                return Err(malformed());
            }
            position = after(text, start + 9, "]]>")?;
            continue;
        }
        if rest.starts_with("<?") {
            position = after(text, start + 2, "?>")?;
            continue;
        }
        if rest.starts_with("<!") {
            return Err(malformed());
        }
        if rest.starts_with("</") {
            let (name, end) = end_tag(text, start)?;
            let frame = stack.pop().ok_or_else(malformed)?;
            if frame.name != name {
                return Err(malformed());
            }
            if frame.remove {
                edits.push(Edit::remove(frame.start, end));
            }
            position = end;
            continue;
        }

        let tag = start_tag(text, start)?;
        elements += 1;
        if elements > MAX_ELEMENTS {
            return Err(Error::TooMany {
                what: "XMP XML elements",
                limit: MAX_ELEMENTS,
            });
        }
        if stack.len() >= MAX_DEPTH {
            return Err(Error::TooMany {
                what: "XMP XML nesting depth",
                limit: MAX_DEPTH,
            });
        }
        if stack.is_empty() {
            roots += 1;
            if roots > 1 {
                return Err(malformed());
            }
        }

        let parent = stack.last();
        let hidden = parent.is_some_and(|frame| frame.hidden || frame.remove);
        let description_parent = parent.is_some_and(|frame| frame.name == "rdf:Description");
        let remove = !hidden && description_parent && modeled(tag.name);
        if !hidden && tag.name == "rdf:Description" {
            for attribute in &tag.attributes {
                if modeled(attribute.name) {
                    edits.push(Edit::remove(attribute.start, attribute.end));
                }
            }
        }
        if !hidden && tag.name == "rdf:RDF" && !inserted {
            if let Some(slash) = tag.slash {
                edits.push(Edit {
                    start: slash,
                    end: tag.end,
                    replacement: Some(format!(">{canonical}</rdf:RDF>\n")),
                });
            } else {
                edits.push(Edit::insert(tag.end, format!("{canonical}\n")));
            }
            inserted = true;
        }

        if tag.slash.is_some() {
            if remove {
                edits.push(Edit::remove(start, tag.end));
            }
        } else {
            stack.push(Frame {
                name: tag.name,
                start,
                remove,
                hidden,
            });
        }
        position = tag.end;
    }

    if !stack.is_empty() || roots != 1 || !inserted || position != text.len() {
        return Err(malformed());
    }
    Ok(edits)
}

fn outside_text(text: &str, bom: bool) -> Result<()> {
    let text = if bom {
        text.strip_prefix('\u{feff}').unwrap_or(text)
    } else {
        text
    };
    if text.trim().is_empty() {
        Ok(())
    } else {
        Err(malformed())
    }
}

fn text_content(text: &str) -> Result<()> {
    if text.contains("]]>") {
        return Err(malformed());
    }
    entities(text)
}

fn after(text: &str, from: usize, close: &str) -> Result<usize> {
    text[from..]
        .find(close)
        .map(|offset| from + offset + close.len())
        .ok_or_else(malformed)
}

fn end_tag(text: &str, start: usize) -> Result<(&str, usize)> {
    let end = after(text, start + 2, ">")?;
    let inner = &text[start + 2..end - 1];
    let name_end = inner.find(char::is_whitespace).unwrap_or(inner.len());
    let (name, rest) = inner.split_at(name_end);
    if !valid_name(name) || !rest.trim().is_empty() {
        return Err(malformed());
    }
    Ok((name, end))
}

fn start_tag(text: &str, start: usize) -> Result<Tag<'_>> {
    let bytes = text.as_bytes();
    let mut cursor = start + 1;
    let name_start = cursor;
    while cursor < bytes.len() && !space(bytes[cursor]) && !matches!(bytes[cursor], b'/' | b'>') {
        cursor += 1;
    }
    let name = &text[name_start..cursor];
    if !valid_name(name) {
        return Err(malformed());
    }
    let mut attributes = Vec::new();
    loop {
        while cursor < bytes.len() && space(bytes[cursor]) {
            cursor += 1;
        }
        match bytes.get(cursor) {
            Some(b'>') => {
                return Ok(Tag {
                    name,
                    end: cursor + 1,
                    slash: None,
                    attributes,
                });
            }
            Some(b'/') if bytes.get(cursor + 1) == Some(&b'>') => {
                return Ok(Tag {
                    name,
                    end: cursor + 2,
                    slash: Some(cursor),
                    attributes,
                });
            }
            None => return Err(malformed()),
            _ => {}
        }
        if attributes.len() >= MAX_ATTRIBUTES {
            return Err(Error::TooMany {
                what: "XMP XML attributes per element",
                limit: MAX_ATTRIBUTES,
            });
        }
        let attribute_start = cursor;
        while cursor < bytes.len()
            && !space(bytes[cursor])
            && !matches!(bytes[cursor], b'=' | b'/' | b'>')
        {
            cursor += 1;
        }
        let attribute_name = &text[attribute_start..cursor];
        if !valid_name(attribute_name)
            || attributes
                .iter()
                .any(|attribute: &Attribute<'_>| attribute.name == attribute_name)
        {
            return Err(malformed());
        }
        while cursor < bytes.len() && space(bytes[cursor]) {
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b'=') {
            return Err(malformed());
        }
        cursor += 1;
        while cursor < bytes.len() && space(bytes[cursor]) {
            cursor += 1;
        }
        let quote = *bytes.get(cursor).ok_or_else(malformed)?;
        if !matches!(quote, b'\'' | b'"') {
            return Err(malformed());
        }
        cursor += 1;
        let value_start = cursor;
        while cursor < bytes.len() && bytes[cursor] != quote {
            if bytes[cursor] == b'<' {
                return Err(malformed());
            }
            cursor += 1;
        }
        if cursor == bytes.len() {
            return Err(malformed());
        }
        entities(&text[value_start..cursor])?;
        cursor += 1;
        attributes.push(Attribute {
            name: attribute_name,
            start: attribute_start,
            end: cursor,
        });
    }
}

fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn valid_name(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !(first.is_alphabetic() || matches!(first, '_' | ':'))
        || characters.clone().any(|character| {
            !(character.is_alphanumeric() || matches!(character, '_' | ':' | '-' | '.' | '\u{b7}'))
        })
    {
        return false;
    }
    !name.ends_with(':') && !name.contains("::")
}

fn modeled(name: &str) -> bool {
    matches!(
        name,
        "dc:title"
            | "dc:creator"
            | "dc:description"
            | "dc:subject"
            | "dc:language"
            | "pdf:Producer"
            | "xmp:CreateDate"
            | "xmp:ModifyDate"
            | "pdfaid:part"
            | "pdfaid:conformance"
    )
}

fn entities(text: &str) -> Result<()> {
    let mut rest = text;
    while let Some(ampersand) = rest.find('&') {
        rest = &rest[ampersand + 1..];
        let end = rest.find(';').ok_or_else(malformed)?;
        let entity = &rest[..end];
        let valid = match entity {
            "amp" | "lt" | "gt" | "apos" | "quot" => true,
            _ => numeric_entity(entity).is_some_and(valid_xml_character),
        };
        if !valid {
            return Err(malformed());
        }
        rest = &rest[end + 1..];
    }
    Ok(())
}

fn numeric_entity(entity: &str) -> Option<u32> {
    let digits = entity.strip_prefix('#')?;
    let (digits, radix) = digits
        .strip_prefix('x')
        .map_or((digits, 10), |hex| (hex, 16));
    if digits.is_empty() {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
}

fn valid_xml_character(value: u32) -> bool {
    matches!(value, 0x9 | 0xa | 0xd | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x10ffff)
}

fn apply(text: &str, mut edits: Vec<Edit>) -> Result<Vec<u8>> {
    edits.sort_by_key(|edit| edit.start);
    let bytes = text.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut cursor = 0;
    for edit in edits {
        if edit.start < cursor || edit.end < edit.start || edit.end > bytes.len() {
            return Err(malformed());
        }
        output.extend_from_slice(&bytes[cursor..edit.start]);
        if let Some(replacement) = &edit.replacement {
            output.extend_from_slice(replacement.as_bytes());
        }
        cursor = edit.end;
    }
    output.extend_from_slice(&bytes[cursor..]);
    Ok(output)
}
