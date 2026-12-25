//! Append code-space and code → CID ranges to the generated predefined CMaps.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::push_varint;

#[derive(Debug)]
enum Token {
    Hex(u32, u8),
    Number(u32),
    Keyword(String),
}

#[derive(Debug, Default)]
struct Parsed {
    spaces: BTreeSet<(u8, u32, u32)>,
    mappings: BTreeMap<(u8, u32), u32>,
}

/// Match each generated text table to its Adobe source and append its CID data.
pub(crate) fn generate(vendor: &Path, data: &Path) -> Result<(), String> {
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(vendor).map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if !path.is_file() || path.extension().is_some_and(|ext| ext == "md") {
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        let ordering =
            ordering(&bytes).ok_or_else(|| format!("{}: missing /Ordering", path.display()))?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{}: invalid name", path.display()))?;
        let source = name.strip_suffix("-H").unwrap_or(name);
        sources.push((
            format!("{}{}", normalized(&ordering), normalized(source)),
            bytes,
        ));
    }
    let mut paths: Vec<PathBuf> = std::fs::read_dir(data)
        .map_err(|error| error.to_string())?
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|error| error.to_string())
        })
        .collect::<Result<_, _>>()?;
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "bin"));
    paths.sort();
    let mut total = 0_usize;
    for path in paths {
        let stem = path
            .file_stem()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{}: invalid name", path.display()))?;
        let mut key = normalized(stem);
        if key.ends_with('h') {
            key.pop();
        }
        const REQUIRED: &[&str] = &[
            "japan190msrksj",
            "japan1unijisucs2",
            "japan1euc",
            "gb1gbkeuc",
            "gb1gbeuc",
            "cns1b5pc",
            "cns1cnseuc",
            "cns1cnseucv",
            "korea1kscmsuhc",
            "korea1ksceuc",
        ];
        if !REQUIRED.contains(&key.as_str()) {
            continue;
        }
        let matches: Vec<&[u8]> = sources
            .iter()
            .filter(|(source, _)| *source == key)
            .map(|(_, bytes)| bytes.as_slice())
            .collect();
        let [source] = matches.as_slice() else {
            return Err(format!(
                "{}: expected one Adobe source for key {key}, found {}",
                path.display(),
                matches.len()
            ));
        };
        let parsed = parse(source)?;
        let payload = build(&parsed)?;
        let old = std::fs::read(&path).map_err(|error| error.to_string())?;
        let original = strip_appendix(&old).unwrap_or(old.as_slice());
        let mut appendix = vec![0x80; 5];
        appendix.extend_from_slice(&payload);
        let mut out = original.to_vec();
        out.extend_from_slice(&appendix);
        out.extend_from_slice(
            &u32::try_from(appendix.len())
                .map_err(|error| error.to_string())?
                .to_be_bytes(),
        );
        out.extend_from_slice(b"P2CC");
        total += appendix.len() + 8;
        if out != old {
            std::fs::write(&path, out).map_err(|error| error.to_string())?;
        }
        println!(
            "{}: {} code spaces, {} CID mappings, {} appendix bytes",
            path.display(),
            parsed.spaces.len(),
            parsed.mappings.len(),
            appendix.len() + 8
        );
    }
    println!("predefined CMap rendering appendices: {total} bytes");
    Ok(())
}

fn normalized(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

fn ordering(data: &[u8]) -> Option<String> {
    let marker = b"/Ordering (";
    let start = data
        .windows(marker.len())
        .position(|window| window == marker)?
        + marker.len();
    let end = data[start..].iter().position(|byte| *byte == b')')? + start;
    std::str::from_utf8(&data[start..end])
        .ok()
        .map(str::to_owned)
}

/// Remove a previous rendering appendix so this generator is idempotent.
fn strip_appendix(data: &[u8]) -> Option<&[u8]> {
    let footer = data.len().checked_sub(8)?;
    if data.get(footer + 4..) != Some(b"P2CC".as_slice()) {
        return None;
    }
    let length = u32::from_be_bytes(data.get(footer..footer + 4)?.try_into().ok()?) as usize;
    let start = footer.checked_sub(length)?;
    (data.get(start..start + 5)? == [0x80; 5]).then_some(&data[..start])
}

fn parse(data: &[u8]) -> Result<Parsed, String> {
    let tokens = lex(data)?;
    let mut parsed = Parsed::default();
    let mut position = 0_usize;
    while position < tokens.len() {
        match &tokens[position] {
            Token::Keyword(keyword) if keyword == "begincodespacerange" => {
                position += 1;
                while let (Some(Token::Hex(low, width)), Some(Token::Hex(high, high_width))) =
                    (tokens.get(position), tokens.get(position + 1))
                {
                    if width != high_width || low > high {
                        return Err("invalid predefined codespace range".to_owned());
                    }
                    parsed.spaces.insert((*width, *low, *high));
                    position += 2;
                }
            }
            Token::Keyword(keyword)
                if keyword == "begincidrange" || keyword == "beginnotdefrange" =>
            {
                position += 1;
                while let (
                    Some(Token::Hex(low, width)),
                    Some(Token::Hex(high, high_width)),
                    Some(Token::Number(cid)),
                ) = (
                    tokens.get(position),
                    tokens.get(position + 1),
                    tokens.get(position + 2),
                ) {
                    if width != high_width || low > high {
                        return Err("invalid predefined CID range".to_owned());
                    }
                    for code in *low..=*high {
                        parsed.mappings.insert((*width, code), *cid + (code - *low));
                    }
                    position += 3;
                }
            }
            Token::Keyword(keyword)
                if keyword == "begincidchar" || keyword == "beginnotdefchar" =>
            {
                position += 1;
                while let (Some(Token::Hex(code, width)), Some(Token::Number(cid))) =
                    (tokens.get(position), tokens.get(position + 1))
                {
                    parsed.mappings.insert((*width, *code), *cid);
                    position += 2;
                }
            }
            _ => position += 1,
        }
    }
    if parsed.spaces.is_empty() || parsed.mappings.is_empty() {
        return Err("predefined CMap has no rendering mappings".to_owned());
    }
    Ok(parsed)
}

fn build(parsed: &Parsed) -> Result<Vec<u8>, String> {
    let ranges = compress(&parsed.mappings);
    let mut out = vec![
        u8::try_from(parsed.spaces.len()).map_err(|error| error.to_string())?,
        0,
    ];
    out.extend_from_slice(
        &u16::try_from(ranges.len())
            .map_err(|error| error.to_string())?
            .to_be_bytes(),
    );
    let mut previous = 0_u32;
    for (length, low, high) in &parsed.spaces {
        out.push(*length);
        push_varint(&mut out, *low - previous);
        push_varint(&mut out, *high - *low);
        previous = *low;
    }
    previous = 0;
    let mut previous_cid = 0_u32;
    for (length, low, high, cid) in ranges {
        out.push(length);
        push_varint(&mut out, low - previous);
        push_varint(&mut out, high - low);
        let delta = i64::from(cid) - i64::from(previous_cid);
        let zigzag = ((delta << 1) ^ (delta >> 63)) as u64;
        push_varint(
            &mut out,
            u32::try_from(zigzag).map_err(|error| error.to_string())?,
        );
        previous = low;
        previous_cid = cid;
    }
    Ok(out)
}

/// Merge adjacent codes whose CIDs advance together; later source entries win.
fn compress(mappings: &BTreeMap<(u8, u32), u32>) -> Vec<(u8, u32, u32, u32)> {
    let mut ranges: Vec<(u8, u32, u32, u32)> = Vec::new();
    for ((length, code), cid) in mappings {
        if let Some((last_length, low, high, first_cid)) = ranges.last_mut()
            && *last_length == *length
            && *high + 1 == *code
            && *first_cid + (*code - *low) == *cid
        {
            *high = *code;
            continue;
        }
        ranges.push((*length, *code, *code, *cid));
    }
    ranges
}

fn lex(data: &[u8]) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut index = 0_usize;
    while index < data.len() {
        match data[index] {
            b'%' => {
                while index < data.len() && data[index] != b'\n' {
                    index += 1;
                }
            }
            b'<' if data.get(index + 1) != Some(&b'<') => {
                index += 1;
                let mut value = 0_u32;
                let mut digits = 0_u8;
                while index < data.len() && data[index] != b'>' {
                    let digit = match data[index] {
                        byte @ b'0'..=b'9' => u32::from(byte - b'0'),
                        byte @ b'a'..=b'f' => u32::from(byte - b'a') + 10,
                        byte @ b'A'..=b'F' => u32::from(byte - b'A') + 10,
                        _ => {
                            index += 1;
                            continue;
                        }
                    };
                    value = (value << 4) | digit;
                    digits += 1;
                    index += 1;
                }
                index += 1;
                if digits == 0 || digits > 8 || !digits.is_multiple_of(2) {
                    return Err("invalid predefined CMap hex code".to_owned());
                }
                tokens.push(Token::Hex(value, digits / 2));
            }
            b'0'..=b'9' => {
                let start = index;
                while index < data.len() && data[index].is_ascii_digit() {
                    index += 1;
                }
                let number = std::str::from_utf8(&data[start..index])
                    .map_err(|error| error.to_string())?
                    .parse()
                    .map_err(|error: std::num::ParseIntError| error.to_string())?;
                tokens.push(Token::Number(number));
            }
            byte if byte.is_ascii_alphabetic() || byte == b'-' => {
                let start = index;
                while index < data.len()
                    && (data[index].is_ascii_alphanumeric() || data[index] == b'-')
                {
                    index += 1;
                }
                tokens.push(Token::Keyword(
                    std::str::from_utf8(&data[start..index])
                        .map_err(|error| error.to_string())?
                        .to_owned(),
                ));
            }
            _ => index += 1,
        }
    }
    Ok(tokens)
}
