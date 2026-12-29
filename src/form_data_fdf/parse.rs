use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::caps;
use crate::error::{Error, Result};
use crate::form_data::{FormData, FormDataField};
use crate::forms::{ChoiceOption, FieldKind};
use crate::lexer::Token;
use crate::object::{Dictionary, Object, ObjectId};
use crate::parser::Parser;

use super::{MAX_FDF_BYTES, MAX_FIELDS, MAX_OPTIONS};

pub(super) fn parse(bytes: &[u8]) -> Result<FormData> {
    if bytes.len() > MAX_FDF_BYTES {
        return Err(Error::TooMany {
            what: "an FDF input",
            limit: MAX_FDF_BYTES,
        });
    }
    check_header(bytes)?;
    let mut parser = Parser::new(bytes);
    let indirect = parser.parse_indirect_object()?;
    let Object::Dictionary(root) = indirect.object else {
        return Err(Error::malformed("FDF root object"));
    };
    match parser.next_token()? {
        Token::Keyword(keyword) if keyword == b"trailer" => {}
        Token::Eof => return Err(Error::unexpected_eof("FDF trailer")),
        _ => return Err(Error::malformed("FDF trailer keyword")),
    }
    let trailer_object = parser.parse_object()?;
    if !matches!(parser.next_token()?, Token::Eof) {
        return Err(Error::malformed("trailing data after FDF trailer"));
    }
    let Object::Dictionary(trailer) = trailer_object else {
        return Err(Error::malformed("FDF trailer dictionary"));
    };
    check_trailer(&trailer, indirect.id)?;
    if !ends_with_eof(bytes) {
        return Err(Error::malformed("FDF %%EOF marker"));
    }
    parse_root(&root, indirect.id)
}

fn check_header(bytes: &[u8]) -> Result<()> {
    let Some(end) = bytes
        .iter()
        .position(|&byte| byte == b'\n' || byte == b'\r')
    else {
        return Err(Error::unexpected_eof("FDF header"));
    };
    let header = &bytes[..end];
    if !header.starts_with(b"%FDF-") || header.len() == 5 {
        return Err(Error::malformed("FDF header"));
    }
    Ok(())
}

fn ends_with_eof(bytes: &[u8]) -> bool {
    let mut end = bytes.len();
    while end > 0 && matches!(bytes[end - 1], b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x00) {
        end -= 1;
    }
    end >= 5 && &bytes[end - 5..end] == b"%%EOF"
}

fn check_trailer(trailer: &Dictionary, root_id: ObjectId) -> Result<()> {
    for (key, _) in trailer.iter() {
        if key != b"Root" {
            return Err(Error::form(format!(
                "FDF trailer: unknown key /{}",
                lossy(key)
            )));
        }
    }
    match trailer.get(b"Root") {
        Some(Object::Reference(id)) if *id == root_id => Ok(()),
        Some(Object::Reference(_)) => Err(Error::form(
            "FDF trailer: /Root must reference the FDF object",
        )),
        Some(_) => Err(Error::form(
            "FDF trailer: /Root must be an indirect reference",
        )),
        None => Err(Error::form("FDF trailer: missing /Root")),
    }
}

fn parse_root(root: &Dictionary, root_id: ObjectId) -> Result<FormData> {
    let mut fdf = None;
    for (key, value) in root.iter() {
        match key {
            b"FDF" => fdf = Some(value),
            other => {
                return Err(Error::form(format!(
                    "FDF root {} object: unknown key /{}",
                    root_id.number,
                    lossy(other)
                )));
            }
        }
    }
    let Some(Object::Dictionary(fdf)) = fdf else {
        return Err(Error::form("FDF root: missing /FDF dictionary"));
    };
    let mut fields = None;
    for (key, value) in fdf.iter() {
        match key {
            b"Fields" => fields = Some(value),
            other => {
                return Err(Error::form(format!(
                    "FDF dictionary: unknown key /{}",
                    lossy(other)
                )));
            }
        }
    }
    let Some(Object::Array(items)) = fields else {
        return Err(Error::form("FDF dictionary: missing /Fields array"));
    };
    if items.len() > MAX_FIELDS {
        return Err(Error::TooMany {
            what: "FDF form fields",
            limit: MAX_FIELDS,
        });
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Object::Dictionary(dict) = item else {
            return Err(Error::form(format!(
                "FDF field {}: expected a dictionary",
                index + 1
            )));
        };
        out.push(parse_field(dict, index + 1)?);
    }
    Ok(FormData { fields: out })
}

fn parse_field(dict: &Dictionary, index: usize) -> Result<FormDataField> {
    let path = format!("FDF field {index}");
    let mut name = None;
    let mut kind = None;
    let mut raw_value = None;
    let mut raw_default = None;
    let mut raw_options = None;
    let mut raw_indices = None;
    for (key, value) in dict.iter() {
        match key {
            b"T" => name = Some(parse_text(value, &path, "/T")?),
            b"FT" => kind = Some(parse_kind(value, &path)?),
            b"V" => raw_value = Some(value),
            b"DV" => raw_default = Some(value),
            b"Opt" => raw_options = Some(value),
            b"I" => raw_indices = Some(value),
            other => {
                return Err(Error::form(format!(
                    "{path}: unknown key /{}",
                    lossy(other)
                )));
            }
        }
    }
    let name = name.ok_or_else(|| Error::form(format!("{path}: missing `/T`")))?;
    let kind = kind.ok_or_else(|| Error::form(format!("{path}: missing `/FT`")))?;
    let path = format!("FDF field `{name}`");
    match kind {
        FieldKind::Signature => {
            if raw_value.is_some()
                || raw_default.is_some()
                || raw_options.is_some()
                || raw_indices.is_some()
            {
                return Err(Error::form(format!(
                    "{path}: signature field carries no value, default or choices"
                )));
            }
            Ok(FormDataField {
                name,
                kind,
                value: None,
                values: Vec::new(),
                default: None,
                choices: Vec::new(),
            })
        }
        FieldKind::Text => {
            if raw_options.is_some() || raw_indices.is_some() {
                return Err(Error::form(format!(
                    "{path}: `/Opt` and `/I` are only valid for choice fields"
                )));
            }
            Ok(FormDataField {
                name,
                kind,
                value: raw_value.map(|v| parse_text(v, &path, "/V")).transpose()?,
                values: Vec::new(),
                default: raw_default
                    .map(|v| parse_text(v, &path, "/DV"))
                    .transpose()?,
                choices: Vec::new(),
            })
        }
        FieldKind::Button => {
            if raw_options.is_some() || raw_indices.is_some() {
                return Err(Error::form(format!(
                    "{path}: `/Opt` and `/I` are only valid for choice fields"
                )));
            }
            Ok(FormDataField {
                name,
                kind,
                value: raw_value
                    .map(|v| parse_button_value(v, &path, "/V"))
                    .transpose()?,
                values: Vec::new(),
                default: raw_default
                    .map(|v| parse_button_value(v, &path, "/DV"))
                    .transpose()?,
                choices: Vec::new(),
            })
        }
        FieldKind::Choice => {
            let choices = match raw_options {
                Some(value) => parse_options(value, &path)?,
                None => Vec::new(),
            };
            let mut values = match raw_value {
                Some(value) => parse_choice_values(value, &path)?,
                None => Vec::new(),
            };
            if let Some(raw_indices) = raw_indices {
                if choices.is_empty() {
                    return Err(Error::form(format!("{path}: `/I` requires `/Opt`")));
                }
                let indices = parse_indices(raw_indices, &path, choices.len())?;
                let selected: Vec<String> = indices
                    .iter()
                    .map(|&index| choices[index].export.clone())
                    .collect();
                if raw_value.is_some() {
                    if values != selected {
                        return Err(Error::form(format!("{path}: `/V` and `/I` disagree")));
                    }
                } else {
                    values = selected;
                }
            }
            let value = values.first().cloned();
            let default = raw_default
                .map(|v| parse_text(v, &path, "/DV"))
                .transpose()?;
            Ok(FormDataField {
                name,
                kind,
                value,
                values,
                default,
                choices,
            })
        }
    }
}

fn parse_text(value: &Object, path: &str, key: &str) -> Result<String> {
    let Object::String(string) = value else {
        return Err(Error::form(format!("{path}: `{key}` must be a string")));
    };
    caps::text(string)
}

fn parse_button_value(value: &Object, path: &str, key: &str) -> Result<String> {
    match value {
        Object::String(string) => caps::text(string),
        Object::Name(name) => caps::bytes(name),
        _ => Err(Error::form(format!(
            "{path}: `{key}` must be a name or a string"
        ))),
    }
}

fn parse_kind(value: &Object, path: &str) -> Result<FieldKind> {
    let Object::Name(name) = value else {
        return Err(Error::form(format!("{path}: `/FT` must be a name")));
    };
    FieldKind::from_name(name)
        .ok_or_else(|| Error::form(format!("{path}: unknown kind /{}", lossy(name))))
}

fn parse_options(value: &Object, path: &str) -> Result<Vec<ChoiceOption>> {
    let Object::Array(items) = value else {
        return Err(Error::form(format!("{path}: `/Opt` must be an array")));
    };
    if items.len() > MAX_OPTIONS {
        return Err(Error::TooMany {
            what: "a field's /Opt choices",
            limit: MAX_OPTIONS,
        });
    }
    let mut choices = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Object::String(string) => {
                let text = caps::text(string)?;
                choices.push(ChoiceOption {
                    export: text.clone(),
                    display: text,
                });
            }
            Object::Array(pair) => {
                if pair.len() != 2 {
                    return Err(Error::form(format!(
                        "{path}: `/Opt` pair entries must hold two strings"
                    )));
                }
                let (Object::String(export), Object::String(display)) = (&pair[0], &pair[1]) else {
                    return Err(Error::form(format!(
                        "{path}: `/Opt` pair entries must hold two strings"
                    )));
                };
                choices.push(ChoiceOption {
                    export: caps::text(export)?,
                    display: caps::text(display)?,
                });
            }
            _ => {
                return Err(Error::form(format!(
                    "{path}: `/Opt` entries must be strings or two-string arrays"
                )));
            }
        }
    }
    Ok(choices)
}

fn parse_choice_values(value: &Object, path: &str) -> Result<Vec<String>> {
    match value {
        Object::String(string) => {
            let text = caps::text(string)?;
            if text.is_empty() {
                Ok(Vec::new())
            } else {
                Ok(vec![text])
            }
        }
        Object::Array(items) => {
            if items.len() > MAX_OPTIONS {
                return Err(Error::TooMany {
                    what: "a field's selected values",
                    limit: MAX_OPTIONS,
                });
            }
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                let Object::String(string) = item else {
                    return Err(Error::form(format!("{path}: `/V` entries must be strings")));
                };
                values.push(caps::text(string)?);
            }
            if values.len() == 1 && values[0].is_empty() {
                values.clear();
            }
            Ok(values)
        }
        _ => Err(Error::form(format!(
            "{path}: `/V` must be a string or an array of strings"
        ))),
    }
}

fn parse_indices(value: &Object, path: &str, options: usize) -> Result<Vec<usize>> {
    let Object::Array(items) = value else {
        return Err(Error::form(format!("{path}: `/I` must be an array")));
    };
    if items.len() > MAX_OPTIONS {
        return Err(Error::TooMany {
            what: "a field's selected indices",
            limit: MAX_OPTIONS,
        });
    }
    let mut indices = Vec::with_capacity(items.len());
    for item in items {
        let Object::Integer(number) = item else {
            return Err(Error::form(format!(
                "{path}: `/I` entries must be integers"
            )));
        };
        let index = usize::try_from(*number)
            .map_err(|_| Error::form(format!("{path}: `/I` index {number} is out of range")))?;
        if index >= options {
            return Err(Error::form(format!(
                "{path}: `/I` index {index} is out of range for {options} choices"
            )));
        }
        indices.push(index);
    }
    Ok(indices)
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
