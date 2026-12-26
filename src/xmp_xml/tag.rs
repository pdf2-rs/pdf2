//! Start-tag scanner for the bounded XMP read model.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use super::{
    Attribute, Error, MAX_ATTRIBUTES_PER_ELEMENT, Result, budget::Budget, decoded_entities,
    malformed, space, valid_characters, valid_name,
};

pub(super) struct Tag<'a> {
    pub(super) name: &'a str,
    pub(super) end: usize,
    pub(super) slash: Option<usize>,
    pub(super) attributes: Vec<Attribute<'a>>,
}

pub(super) fn start_tag<'a>(
    text: &'a str,
    start: usize,
    strict: bool,
    budget: &mut Budget,
) -> Result<Tag<'a>> {
    let bytes = text.as_bytes();
    let mut cursor = start + 1;
    let name_start = cursor;
    while cursor < bytes.len() && !space(bytes[cursor]) && !matches!(bytes[cursor], b'/' | b'>') {
        cursor += 1;
    }
    let name = &text[name_start..cursor];
    if !valid_name(name, strict) {
        return Err(malformed());
    }
    let mut attributes = Vec::new();
    let mut names = BTreeSet::new();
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
        if attributes.len() >= MAX_ATTRIBUTES_PER_ELEMENT {
            return Err(Error::TooMany {
                what: "XMP XML attributes per element",
                limit: MAX_ATTRIBUTES_PER_ELEMENT,
            });
        }
        budget.attribute()?;
        let attribute_start = cursor;
        while cursor < bytes.len()
            && !space(bytes[cursor])
            && !matches!(bytes[cursor], b'=' | b'/' | b'>')
        {
            cursor += 1;
        }
        let attribute_name = &text[attribute_start..cursor];
        if !valid_name(attribute_name, strict) || !names.insert(attribute_name) {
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
        budget.bytes(raw_value.len())?;
        let value = decoded_entities(raw_value, strict, true)?;
        cursor += 1;
        if strict
            && bytes
                .get(cursor)
                .is_some_and(|byte| !space(*byte) && !matches!(*byte, b'/' | b'>'))
        {
            return Err(malformed());
        }
        attributes.push(Attribute {
            name: attribute_name,
            value,
            namespace: None,
            start: attribute_start,
            end: cursor,
        });
    }
}
