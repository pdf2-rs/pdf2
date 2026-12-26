//! XML character, name, entity and processing-instruction productions.

use alloc::string::String;

use super::{Result, malformed};

pub(super) fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

pub(super) fn trim_xml(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\r', '\n'])
}

fn name_start(character: char) -> bool {
    matches!(
        character as u32,
        0x3a
            | 0x41..=0x5a
            | 0x5f
            | 0x61..=0x7a
            | 0xc0..=0xd6
            | 0xd8..=0xf6
            | 0xf8..=0x2ff
            | 0x370..=0x37d
            | 0x37f..=0x1fff
            | 0x200c..=0x200d
            | 0x2070..=0x218f
            | 0x2c00..=0x2fef
            | 0x3001..=0xd7ff
            | 0xf900..=0xfdcf
            | 0xfdf0..=0xfffd
            | 0x10000..=0xeffff
    )
}

fn name_char(character: char) -> bool {
    name_start(character)
        || matches!(
            character as u32,
            0x2d | 0x2e | 0x30..=0x39 | 0xb7 | 0x300..=0x36f | 0x203f..=0x2040
        )
}

fn xml_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(name_start) && characters.all(name_char)
}

fn legacy_name(name: &str) -> bool {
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

pub(super) fn valid_name(name: &str, strict: bool) -> bool {
    if strict {
        xml_name(name)
    } else {
        legacy_name(name)
    }
}

pub(super) fn valid_ncname(name: &str) -> bool {
    !name.contains(':') && xml_name(name)
}

pub(super) fn valid_characters(text: &str) -> Result<()> {
    if text
        .chars()
        .any(|character| !valid_xml_character(character as u32))
    {
        Err(malformed())
    } else {
        Ok(())
    }
}

fn valid_xml_character(value: u32) -> bool {
    matches!(value, 0x9 | 0xa | 0xd | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x10ffff)
}

fn numeric_entity(entity: &str, strict: bool) -> Option<u32> {
    let digits = entity.strip_prefix('#')?;
    let (digits, radix) = digits
        .strip_prefix('x')
        .map_or((digits, 10), |hex| (hex, 16));
    if digits.is_empty() || strict && !digits.chars().all(|character| character.is_digit(radix)) {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
}

/// Normalize literal line ends in CDATA without expanding entity-looking text.
pub(super) fn normalized_cdata(text: &str, strict: bool) -> String {
    if !strict {
        return String::from(text);
    }
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        if character == '\r' {
            output.push('\n');
            rest = &rest[1..];
            if rest.starts_with('\n') {
                rest = &rest[1..];
            }
        } else {
            output.push(character);
            rest = &rest[character.len_utf8()..];
        }
    }
    output
}

/// Decode predefined/numeric entities. Strict mode also applies XML line-end
/// normalization and CDATA-attribute whitespace normalization; character
/// references remain the referenced character rather than being normalized.
pub(super) fn decoded_entities(text: &str, strict: bool, attribute: bool) -> Result<String> {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(entity) = rest.strip_prefix('&') {
            let end = entity.find(';').ok_or_else(malformed)?;
            let name = &entity[..end];
            match name {
                "amp" => output.push('&'),
                "lt" => output.push('<'),
                "gt" => output.push('>'),
                "apos" => output.push('\''),
                "quot" => output.push('"'),
                _ => {
                    let value = numeric_entity(name, strict).ok_or_else(malformed)?;
                    if !valid_xml_character(value) {
                        return Err(malformed());
                    }
                    output.push(char::from_u32(value).ok_or_else(malformed)?);
                }
            }
            rest = &entity[end + 1..];
            continue;
        }
        let character = rest.chars().next().ok_or_else(malformed)?;
        match character {
            '\r' if strict => {
                output.push(if attribute { ' ' } else { '\n' });
                rest = &rest[1..];
                if rest.starts_with('\n') {
                    rest = &rest[1..];
                }
                continue;
            }
            '\n' | '\t' if strict && attribute => output.push(' '),
            _ => output.push(character),
        }
        rest = &rest[character.len_utf8()..];
    }
    Ok(output)
}

pub(super) fn processing_instruction(text: &str, at_start: bool) -> Result<()> {
    let split = text.find([' ', '\t', '\r', '\n']).unwrap_or(text.len());
    let target = &text[..split];
    if target.eq_ignore_ascii_case("xml") {
        if !at_start || target != "xml" {
            return Err(malformed());
        }
        return xml_declaration(&text[split..]);
    }
    if !valid_name(target, true) {
        return Err(malformed());
    }
    Ok(())
}

fn required_space(text: &str) -> Result<&str> {
    if !text.as_bytes().first().is_some_and(|byte| space(*byte)) {
        return Err(malformed());
    }
    Ok(text.trim_start_matches([' ', '\t', '\r', '\n']))
}

fn pseudo_attribute(text: &str) -> Result<(&str, &str, &str)> {
    let text = required_space(text)?;
    let name_end = text
        .find([' ', '\t', '\r', '\n', '='])
        .unwrap_or(text.len());
    let name = &text[..name_end];
    let rest = text[name_end..].trim_start_matches([' ', '\t', '\r', '\n']);
    let rest = rest.strip_prefix('=').ok_or_else(malformed)?;
    let rest = rest.trim_start_matches([' ', '\t', '\r', '\n']);
    let quote = rest.as_bytes().first().copied().ok_or_else(malformed)?;
    if !matches!(quote, b'\'' | b'"') {
        return Err(malformed());
    }
    let value = &rest[1..];
    let end = value.find(quote as char).ok_or_else(malformed)?;
    Ok((name, &value[..end], &value[end + 1..]))
}

fn xml_declaration(text: &str) -> Result<()> {
    let (name, value, rest) = pseudo_attribute(text)?;
    if name != "version" || value != "1.0" {
        return Err(malformed());
    }
    if trim_xml(rest).is_empty() {
        return Ok(());
    }
    let (name, value, rest) = pseudo_attribute(rest)?;
    if name == "encoding" {
        if !value.eq_ignore_ascii_case("utf-8") {
            return Err(malformed());
        }
        if trim_xml(rest).is_empty() {
            return Ok(());
        }
        let (name, value, rest) = pseudo_attribute(rest)?;
        if name != "standalone" || !matches!(value, "yes" | "no") || !trim_xml(rest).is_empty() {
            return Err(malformed());
        }
        return Ok(());
    }
    if name != "standalone" || !matches!(value, "yes" | "no") || !trim_xml(rest).is_empty() {
        return Err(malformed());
    }
    Ok(())
}
