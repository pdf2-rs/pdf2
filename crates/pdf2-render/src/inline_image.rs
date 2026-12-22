//! Inline images (`8.9.7`): an abridged image dictionary between `BI` and `ID`
//! and encoded samples after the single delimiter following `ID`, ended by `EI`.
use pdf2::lexer::{is_delimiter, is_whitespace};
use pdf2::{Dictionary, Document, Error, Object, Parser, Stream, Token};

/// What [`parse_inline_image`] found between `BI` and `EI`.
pub(crate) enum InlineOutcome {
    /// A synthetic image stream ready for the ordinary image decoder.
    Image(Stream),
    /// A filter or codec inline images cannot use; the report names the note.
    Unsupported(&'static [u8]),
}

const MAX_INLINE_ENTRIES: usize = 128;
const MAX_EI_CANDIDATES: usize = 64;

/// Parse the inline image dictionary and payload, leaving `parser` just past
/// its closing `EI`.
pub(crate) fn parse_inline_image(
    document: &Document,
    parser: &mut Parser<'_>,
) -> crate::Result<InlineOutcome> {
    let dict = parse_dictionary(parser)?;
    let content = parser.content();
    let data_start = skip_id_delimiter(content, parser.raw_position());
    let filters = match filter_names(&dict) {
        Ok(names) => names,
        Err(_) => {
            let (_, after) = scan_for_ei(content, data_start, |_| true)
                .ok_or_else(|| Error::malformed("inline image without a closing EI"))?;
            parser.seek(after);
            return Ok(InlineOutcome::Unsupported(b"BI:filter"));
        }
    };
    let shape = classify(&filters);
    if shape == Shape::Unsupported {
        let (_, after) = scan_for_ei(content, data_start, |_| true)
            .ok_or_else(|| Error::malformed("inline image without a closing EI"))?;
        parser.seek(after);
        return Ok(InlineOutcome::Unsupported(b"BI:filter"));
    }
    let expected = expected_decoded_bytes(&dict);
    let (data_end, after) = locate(document, &dict, shape, expected, content, data_start)?;
    parser.seek(after);
    let data = content
        .get(data_start..data_end)
        .unwrap_or_default()
        .to_vec();
    Ok(InlineOutcome::Image(Stream::new(dict, data)))
}

/// The filter-decoded bytes of an inline `/DCTDecode` image: the non-image
/// prefix filters (`/ASCIIHexDecode` and friends) unwound before the JPEG.
#[cfg(feature = "dct")]
pub(crate) fn jpeg_data(document: &Document, stream: &Stream) -> crate::Result<Vec<u8>> {
    let dict = stream.dict();
    let names = filter_names(dict)?;
    let Some((terminal, prefix)) = names.split_last() else {
        return Ok(stream.data().to_vec());
    };
    if terminal.as_slice() != b"DCTDecode" || prefix.is_empty() {
        return Ok(stream.data().to_vec());
    }
    let parms = dict.get(b"DecodeParms");
    let mut chain = Vec::with_capacity(prefix.len());
    for (index, name) in prefix.iter().enumerate() {
        chain.push(pdf2::FilterSpec {
            filter: pdf2::Filter::from_name(name)?,
            parms: decode_parms_at(parms, index)?,
        });
    }
    pdf2::filter::decode_chain_with_limit(stream.data(), &chain, document.decoded_limit())
}

#[cfg(feature = "dct")]
fn decode_parms_at(parms: Option<&Object>, index: usize) -> crate::Result<Option<Dictionary>> {
    match parms {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Dictionary(dict)) => Ok((index == 0).then(|| dict.clone())),
        Some(Object::Array(items)) => match items.get(index) {
            None | Some(Object::Null) => Ok(None),
            Some(Object::Dictionary(dict)) => Ok(Some(dict.clone())),
            _ => Err(Error::malformed(
                "/DecodeParms array entries must be dictionaries or null",
            )),
        },
        Some(_) => Err(Error::malformed(
            "/DecodeParms must be a dictionary or an array",
        )),
    }
}

fn parse_dictionary(parser: &mut Parser<'_>) -> crate::Result<Dictionary> {
    let mut dict = Dictionary::new();
    let mut entries = 0_usize;
    loop {
        if matches!(parser.peek_token()?, Token::Keyword(keyword) if keyword == b"ID") {
            parser.next_token()?;
            return Ok(dict);
        }
        if !matches!(parser.peek_token()?, Token::Name(_)) {
            return Err(Error::malformed("inline image dictionary key"));
        }
        entries += 1;
        if entries > MAX_INLINE_ENTRIES {
            return Err(Error::malformed(
                "inline image dictionary exceeds its entry limit",
            ));
        }
        let key = match parser.next_token()? {
            Token::Name(name) => name,
            _ => return Err(Error::malformed("inline image dictionary key")),
        };
        let mut value = parser.parse_object()?;
        if has_reference(&value) {
            return Err(Error::malformed(
                "indirect reference in an inline image dictionary",
            ));
        }
        let key = canonical_key(&key);
        if key == b"Filter" {
            canonicalize_filter(&mut value);
        }
        dict.insert(key.to_vec(), value);
    }
}

fn has_reference(object: &Object) -> bool {
    match object {
        Object::Reference(_) => true,
        Object::Array(items) => items.iter().any(has_reference),
        Object::Dictionary(dict) => dict.iter().any(|(_, value)| has_reference(value)),
        _ => false,
    }
}
fn canonical_key(key: &[u8]) -> &[u8] {
    match key {
        b"BPC" => b"BitsPerComponent",
        b"CS" => b"ColorSpace",
        b"D" => b"Decode",
        b"DP" => b"DecodeParms",
        b"F" => b"Filter",
        b"H" => b"Height",
        b"IM" => b"ImageMask",
        b"I" => b"Interpolate",
        b"W" => b"Width",
        other => other,
    }
}

const FILTER_NAMES: &[(&[u8], &[u8])] = &[
    (b"AHx", b"ASCIIHexDecode"),
    (b"A85", b"ASCII85Decode"),
    (b"LZW", b"LZWDecode"),
    (b"Fl", b"FlateDecode"),
    (b"RL", b"RunLengthDecode"),
    (b"CCF", b"CCITTFaxDecode"),
    (b"DCT", b"DCTDecode"),
];

fn canonical_filter_name(name: &[u8]) -> Option<&'static [u8]> {
    FILTER_NAMES
        .iter()
        .find(|(short, _)| *short == name)
        .map(|(_, full)| *full)
}

fn canonicalize_filter(value: &mut Object) {
    match value {
        Object::Name(name) => {
            if let Some(canonical) = canonical_filter_name(name) {
                *name = canonical.to_vec();
            }
        }
        Object::Array(items) => {
            for item in items {
                if let Object::Name(name) = item
                    && let Some(canonical) = canonical_filter_name(name)
                {
                    *name = canonical.to_vec();
                }
            }
        }
        _ => {}
    }
}

fn filter_names(dict: &Dictionary) -> crate::Result<Vec<Vec<u8>>> {
    match dict.get(b"Filter") {
        None | Some(Object::Null) => Ok(Vec::new()),
        Some(Object::Name(name)) => Ok(vec![name.clone()]),
        Some(Object::Array(items)) => items
            .iter()
            .map(|item| match item {
                Object::Name(name) => Ok(name.clone()),
                _ => Err(Error::malformed("/Filter array entries must be names")),
            })
            .collect(),
        Some(_) => Err(Error::malformed(
            "/Filter must be a name or an array of names",
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Unfiltered,
    AsciiHex,
    Ascii85,
    RunLength,
    Flate,
    Dct,
    Other,
    Unsupported,
}

fn is_generic(name: &[u8]) -> bool {
    matches!(
        name,
        b"FlateDecode"
            | b"Fl"
            | b"LZWDecode"
            | b"LZW"
            | b"ASCIIHexDecode"
            | b"AHx"
            | b"ASCII85Decode"
            | b"A85"
            | b"RunLengthDecode"
            | b"RL"
    )
}

fn classify(filters: &[Vec<u8>]) -> Shape {
    let Some((terminal, prefix)) = filters.split_last() else {
        return Shape::Unfiltered;
    };
    match terminal.as_slice() {
        b"JPXDecode" | b"JBIG2Decode" => return Shape::Unsupported,
        b"DCTDecode" => {
            return if cfg!(feature = "dct") && prefix.iter().all(|name| is_generic(name)) {
                Shape::Dct
            } else {
                Shape::Unsupported
            };
        }
        b"CCITTFaxDecode" => {
            return if prefix.is_empty() {
                Shape::Other
            } else {
                Shape::Unsupported
            };
        }
        _ => {}
    }
    if !is_generic(terminal) || !prefix.iter().all(|name| is_generic(name)) {
        return Shape::Unsupported;
    }
    if prefix.is_empty() {
        match terminal.as_slice() {
            b"ASCIIHexDecode" | b"AHx" => Shape::AsciiHex,
            b"ASCII85Decode" | b"A85" => Shape::Ascii85,
            b"RunLengthDecode" | b"RL" => Shape::RunLength,
            b"FlateDecode" | b"Fl" => Shape::Flate,
            _ => Shape::Other,
        }
    } else {
        Shape::Other
    }
}

fn expected_decoded_bytes(dict: &Dictionary) -> Option<usize> {
    let mask = matches!(dict.get(b"ImageMask"), Some(Object::Boolean(true)));
    let width = positive_integer(dict, b"Width")?;
    let height = positive_integer(dict, b"Height")?;
    let (components, bits) = if mask {
        (1_usize, 1_usize)
    } else {
        let bits = dict
            .get(b"BitsPerComponent")
            .and_then(Object::as_integer)
            .unwrap_or(8);
        let bits = usize::try_from(bits).ok()?;
        if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
            return None;
        }
        (components_of(dict.get(b"ColorSpace"))?, bits)
    };
    let row_bits = width.checked_mul(components)?.checked_mul(bits)?;
    let row_bytes = row_bits.checked_add(7)? / 8;
    row_bytes.checked_mul(height)
}

fn positive_integer(dict: &Dictionary, key: &[u8]) -> Option<usize> {
    let value = dict.get(key)?.as_integer()?;
    usize::try_from(value).ok().filter(|value| *value > 0)
}
fn components_of(object: Option<&Object>) -> Option<usize> {
    match object? {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"G" | b"CalGray" => Some(1),
            b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(3),
            b"DeviceCMYK" | b"CMYK" => Some(4),
            _ => None,
        },
        Object::Array(items) => match items.first()?.as_name()? {
            b"Indexed" | b"I" => Some(1),
            b"CalRGB" | b"DeviceRGB" | b"RGB" => Some(3),
            b"CalGray" | b"DeviceGray" | b"G" => Some(1),
            b"DeviceCMYK" | b"CMYK" => Some(4),
            b"Separation" => Some(1),
            b"DeviceN" => items.get(1).and_then(Object::as_array).map(<[Object]>::len),
            _ => None,
        },
        _ => None,
    }
}
fn skip_id_delimiter(content: &[u8], after_id: usize) -> usize {
    let Some(&byte) = content.get(after_id) else {
        return after_id;
    };
    if !is_whitespace(byte) {
        return after_id;
    }
    let mut start = after_id + 1;
    if byte == b'\r' && content.get(start) == Some(&b'\n') {
        start += 1;
    }
    start
}

fn locate(
    document: &Document,
    dict: &Dictionary,
    shape: Shape,
    expected: Option<usize>,
    content: &[u8],
    data_start: usize,
) -> crate::Result<(usize, usize)> {
    match shape {
        Shape::Unfiltered => {
            if let Some(expected) = expected
                && let Some(end) = data_start.checked_add(expected)
                && let Some(after) = ei_after_whitespace(content, end)
            {
                return Ok((end, after));
            }
            scan_for_ei(content, data_start, |_| true)
                .ok_or_else(|| Error::malformed("inline image without a closing EI"))
        }
        Shape::AsciiHex | Shape::Ascii85 => {
            let terminator: &[u8] = if shape == Shape::AsciiHex {
                b">"
            } else {
                b"~>"
            };
            if let Some(offset) = content.get(data_start..).and_then(|rest| {
                rest.windows(terminator.len())
                    .position(|window| window == terminator)
            }) {
                let end = data_start + offset + terminator.len();
                if let Some(after) = ei_after_whitespace(content, end) {
                    return Ok((end, after));
                }
            }
            scan_or_error(document, dict, expected, content, data_start)
        }
        Shape::RunLength => {
            let mut at = data_start;
            while let Some(&length) = content.get(at) {
                match length {
                    128 => {
                        at += 1;
                        if let Some(after) = ei_after_whitespace(content, at) {
                            return Ok((at, after));
                        }
                        break;
                    }
                    0..=127 => {
                        let Some(next) = at.checked_add(1 + usize::from(length)) else {
                            break;
                        };
                        if next > content.len() {
                            break;
                        }
                        at = next;
                    }
                    _ => {
                        let Some(next) = at.checked_add(2) else { break };
                        if next > content.len() {
                            break;
                        }
                        at = next;
                    }
                }
            }
            scan_or_error(document, dict, expected, content, data_start)
        }
        Shape::Flate | Shape::Other => scan_or_error(document, dict, expected, content, data_start),
        Shape::Dct => scan_for_ei(content, data_start, |end| {
            let data = &content[data_start..end];
            if !data.starts_with(&[0xFF, 0xD8]) {
                return false;
            }
            let trimmed = trim_whitespace_end(data);
            trimmed.ends_with(&[0xFF, 0xD9])
        })
        .ok_or_else(|| Error::malformed("inline image without a closing EI")),
        Shape::Unsupported => Err(Error::malformed("unsupported inline image filter")),
    }
}
fn trim_whitespace_end(data: &[u8]) -> &[u8] {
    let mut end = data.len();
    while end > 0 && is_whitespace(data[end - 1]) {
        end -= 1;
    }
    &data[..end]
}

fn scan_or_error(
    document: &Document,
    dict: &Dictionary,
    expected: Option<usize>,
    content: &[u8],
    data_start: usize,
) -> crate::Result<(usize, usize)> {
    scan_for_ei(content, data_start, |end| {
        validate_candidate(document, dict, expected, &content[data_start..end])
    })
    .ok_or_else(|| Error::malformed("inline image without a closing EI"))
}

fn validate_candidate(
    document: &Document,
    dict: &Dictionary,
    expected: Option<usize>,
    data: &[u8],
) -> bool {
    let Ok(chain) = pdf2::FilterSpec::from_dict(dict) else {
        return false;
    };
    if chain.is_empty() {
        return expected.is_none_or(|bytes| data.len() >= bytes);
    }
    pdf2::filter::decode_chain_with_limit(data, &chain, document.decoded_limit())
        .is_ok_and(|decoded| expected.is_none_or(|bytes| decoded.len() >= bytes))
}

fn scan_for_ei(
    content: &[u8],
    data_start: usize,
    mut validate: impl FnMut(usize) -> bool,
) -> Option<(usize, usize)> {
    let mut index = data_start;
    let mut attempts = 0_usize;
    let mut fallback = None;
    while index + 2 <= content.len() {
        if content[index] == b'E' && content[index + 1] == b'I' && ei_boundaries(content, index) {
            attempts += 1;
            if attempts > MAX_EI_CANDIDATES {
                break;
            }
            if validate(index) {
                return Some((index, index + 2));
            }
            fallback.get_or_insert((index, index + 2));
        }
        index += 1;
    }
    fallback
}

fn ei_boundaries(content: &[u8], index: usize) -> bool {
    let before =
        index > 0 && (is_whitespace(content[index - 1]) || is_delimiter(content[index - 1]));
    let after = index + 2;
    let separated =
        after >= content.len() || is_whitespace(content[after]) || is_delimiter(content[after]);
    if !before || !separated {
        return false;
    }
    let mut next = after;
    while next < content.len() && is_whitespace(content[next]) {
        next += 1;
    }
    next >= content.len() || (0x21..=0x7e).contains(&content[next])
}

fn ei_after_whitespace(content: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    while at < content.len() && is_whitespace(content[at]) {
        at += 1;
    }
    if content.get(at) == Some(&b'E') && content.get(at + 1) == Some(&b'I') {
        let after = at + 2;
        if after >= content.len() || is_whitespace(content[after]) || is_delimiter(content[after]) {
            return Some(after);
        }
    }
    None
}
