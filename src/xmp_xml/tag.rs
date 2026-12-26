//! Start-tag scanner for the bounded XMP read model.

use alloc::vec::Vec;

use super::{
    Attribute, Error, MAX_ATTRIBUTES, Result, decoded_entities, malformed, space, valid_characters,
    valid_name,
};

pub(super) struct Tag<'a> {
    pub(super) name: &'a str,
    pub(super) end: usize,
    pub(super) slash: Option<usize>,
    pub(super) attributes: Vec<Attribute<'a>>,
}

pub(super) fn start_tag(text: &str, start: usize, strict: bool) -> Result<Tag<'_>> {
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
        let raw_value = &text[value_start..cursor];
        if strict {
            valid_characters(raw_value)?;
        }
        let value = decoded_entities(raw_value, strict)?;
        cursor += 1;
        attributes.push(Attribute {
            name: attribute_name,
            value,
            namespace: None,
            start: attribute_start,
            end: cursor,
        });
    }
}
