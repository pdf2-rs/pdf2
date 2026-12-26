//! Append code-space and code → CID ranges to the generated predefined CMaps.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::push_varint;

#[derive(Debug)]
enum Token {
    Hex(u32, u8),
    Number(u32),
    Keyword(String),
    Name(String),
}

#[derive(Debug, Default)]
struct Parsed {
    spaces: BTreeSet<(u8, u32, u32)>,
    mappings: BTreeMap<(u8, u32), u32>,
    usecmap: Option<String>,
}

#[derive(Debug)]
struct Source {
    key: String,
    name: String,
    parsed: Parsed,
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
            .ok_or_else(|| format!("{}: invalid name", path.display()))?
            .to_owned();
        let parsed = parse(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        let source = name.strip_suffix("-H").unwrap_or(&name);
        sources.push(Source {
            key: format!("{}{}", normalized(&ordering), normalized(source)),
            name,
            parsed,
        });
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
    let mut used_overrides = BTreeSet::new();
    for path in paths {
        let stem = path
            .file_stem()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{}: invalid name", path.display()))?;
        let mut key = normalized(stem);
        if key.ends_with('h') {
            key.pop();
        }
        // The four `*_cid.bin` tables are inverse Unicode maps generated from
        // these sources, not predefined CMaps with an Adobe source of their own.
        if key.ends_with("cid") {
            continue;
        }
        let matches: Vec<&Source> = sources.iter().filter(|source| source.key == key).collect();
        let [source] = matches.as_slice() else {
            return Err(format!(
                "{}: expected one Adobe source for key {key}, found {}",
                path.display(),
                matches.len()
            ));
        };
        if source.parsed.usecmap.is_some() {
            return Err(format!(
                "{}: override source {} has no standalone table",
                path.display(),
                source.name
            ));
        }
        let vertical = if source.name.ends_with("-H") {
            let vertical_key = format!("{key}v");
            let matches: Vec<&Source> = sources
                .iter()
                .filter(|source| source.key == vertical_key)
                .collect();
            match matches.as_slice() {
                [] => None,
                [vertical] if vertical.parsed.usecmap.is_some() => {
                    validate_override(source, vertical)?;
                    used_overrides.insert(vertical.name.clone());
                    Some(&vertical.parsed)
                }
                [_] => None, // CNS-EUC-V is a standalone full mapping.
                _ => {
                    return Err(format!(
                        "{}: expected at most one Adobe source for key {vertical_key}, found {}",
                        path.display(),
                        matches.len()
                    ));
                }
            }
        } else {
            None
        };
        let payload = build(&source.parsed, vertical)?;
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
            "{}: {} code spaces, {} CID mappings, {} vertical overrides, {} appendix bytes",
            path.display(),
            source.parsed.spaces.len(),
            source.parsed.mappings.len(),
            vertical.map_or(0, |parsed| parsed.mappings.len()),
            appendix.len() + 8
        );
    }
    for source in sources
        .iter()
        .filter(|source| source.parsed.usecmap.is_some())
    {
        if !used_overrides.contains(&source.name) {
            return Err(format!(
                "{}: vertical override was not attached to its horizontal table",
                source.name
            ));
        }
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

fn validate_override(horizontal: &Source, vertical: &Source) -> Result<(), String> {
    if vertical.parsed.usecmap.as_deref().map(normalized) != Some(normalized(&horizontal.name)) {
        return Err(format!(
            "{}: usecmap does not name {}",
            vertical.name, horizontal.name
        ));
    }
    if vertical
        .parsed
        .spaces
        .iter()
        .any(|space| !horizontal.parsed.spaces.contains(space))
    {
        return Err(format!(
            "{}: vertical CMap declares a new code space",
            vertical.name
        ));
    }
    for &(length, code) in vertical.parsed.mappings.keys() {
        if !horizontal
            .parsed
            .spaces
            .iter()
            .any(|&(base_length, low, high)| base_length == length && low <= code && code <= high)
        {
            return Err(format!(
                "{}: vertical override {code:x}/{length} is outside the inherited code space",
                vertical.name
            ));
        }
    }
    Ok(())
}

fn parse(data: &[u8]) -> Result<Parsed, String> {
    let tokens = lex(data)?;
    let mut parsed = Parsed::default();
    let mut position = 0_usize;
    while position < tokens.len() {
        match &tokens[position] {
            Token::Name(name)
                if matches!(
                    tokens.get(position + 1),
                    Some(Token::Keyword(keyword)) if keyword == "usecmap"
                ) =>
            {
                parsed.usecmap = Some(name.clone());
                position += 2;
            }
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
    if parsed.usecmap.is_none() && (parsed.spaces.is_empty() || parsed.mappings.is_empty()) {
        return Err("predefined CMap has no rendering mappings".to_owned());
    }
    Ok(parsed)
}

fn build(parsed: &Parsed, vertical: Option<&Parsed>) -> Result<Vec<u8>, String> {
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
    push_ranges(&mut out, &ranges)?;
    if let Some(vertical) = vertical {
        let ranges = compress(&vertical.mappings);
        if !ranges.is_empty() {
            out.extend_from_slice(
                &u16::try_from(ranges.len())
                    .map_err(|error| error.to_string())?
                    .to_be_bytes(),
            );
            push_ranges(&mut out, &ranges)?;
        }
    }
    Ok(out)
}

fn push_ranges(out: &mut Vec<u8>, ranges: &[(u8, u32, u32, u32)]) -> Result<(), String> {
    let mut previous = 0_u32;
    let mut previous_cid = 0_u32;
    for &(length, low, high, cid) in ranges {
        out.push(length);
        push_varint(out, low - previous);
        push_varint(out, high - low);
        let delta = i64::from(cid) - i64::from(previous_cid);
        let zigzag = ((delta << 1) ^ (delta >> 63)) as u64;
        push_varint(
            out,
            u32::try_from(zigzag).map_err(|error| error.to_string())?,
        );
        previous = low;
        previous_cid = cid;
    }
    Ok(())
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
            b'/' => {
                index += 1;
                let start = index;
                while index < data.len()
                    && (data[index].is_ascii_alphanumeric() || data[index] == b'-')
                {
                    index += 1;
                }
                if index > start {
                    tokens.push(Token::Name(
                        std::str::from_utf8(&data[start..index])
                            .map_err(|error| error.to_string())?
                            .to_owned(),
                    ));
                }
            }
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
