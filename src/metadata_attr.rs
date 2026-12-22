//! XMP attribute-form property reading (XMP Specification, RDF/XML syntax).
//!
//! Attributes are read only from start tags, with exact qualified names (so
//! `xdc:title` does not satisfy `dc:title`), XML whitespace around `=`, and
//! quoted values skipped so attribute-looking text inside a value cannot be
//! mistaken for a property.

use alloc::string::String;

/// Read attribute `name` from the first start tag of `text` carrying it.
pub(crate) fn attribute(text: &str, name: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while let Some(offset) = text[index..].find('<') {
        let start = index + offset;
        // Comments, declarations, processing instructions and closing tags do
        // not carry attributes.
        if bytes
            .get(start + 1)
            .is_some_and(|byte| matches!(byte, b'!' | b'?' | b'/'))
        {
            index = start + 1;
            continue;
        }
        let end = tag_end(bytes, start + 1)?;
        if let Some(value) = attribute_in_tag(&text[start + 1..end], name) {
            return Some(value);
        }
        index = end + 1;
    }
    None
}

/// The byte offset of the `>` closing a start tag, ignoring `>` in quotes.
fn tag_end(bytes: &[u8], from: usize) -> Option<usize> {
    let mut quote = None;
    let mut index = from;
    while let Some(&byte) = bytes.get(index) {
        match quote {
            Some(active) if byte == active => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return Some(index),
            None => {}
        }
        index += 1;
    }
    None
}

fn attribute_in_tag(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut index = 0;
    while index < bytes.len()
        && !bytes[index].is_ascii_whitespace()
        && !matches!(bytes[index], b'/' | b'>')
    {
        index += 1;
    }
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || matches!(bytes[index], b'/' | b'>') {
            break;
        }
        let name_start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && !matches!(bytes[index], b'=' | b'/' | b'>')
        {
            index += 1;
        }
        let attr_name = &tag[name_start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if bytes.get(index) != Some(&b'=') {
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let quote = match bytes.get(index).copied() {
            Some(quote @ (b'"' | b'\'')) => {
                index += 1;
                Some(quote)
            }
            _ => None,
        };
        let value_start = index;
        if let Some(quote) = quote {
            while index < bytes.len() && bytes[index] != quote {
                index += 1;
            }
            let value = &tag[value_start..index];
            if index < bytes.len() {
                index += 1;
            }
            if attr_name == name {
                return crate::metadata::clean(value);
            }
        } else {
            while index < bytes.len()
                && !bytes[index].is_ascii_whitespace()
                && !matches!(bytes[index], b'/' | b'>')
            {
                index += 1;
            }
            if attr_name == name {
                return crate::metadata::clean(&tag[value_start..index]);
            }
        }
    }
    None
}
