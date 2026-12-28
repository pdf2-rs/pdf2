//! Inline-image codec payloads: generic prefix filters, codec signatures and
//! the structural end checks that keep an `EI`-like pair inside a payload from
//! ending the inline image.

use super::support::filter_names;
use super::trim_whitespace_end;
use pdf2::{Dictionary, Document, Error, Object};

/// The filter-decoded bytes of an inline image whose terminal filter is one of
/// the codecs this crate decodes itself, with generic prefix filters unwound
/// and the whitespace before `EI` removed.
#[cfg(any(feature = "dct", feature = "jpx", feature = "jbig2"))]
pub(crate) fn codec_data(document: &Document, stream: &pdf2::Stream) -> crate::Result<Vec<u8>> {
    let dict = stream.dict();
    let names = filter_names(dict)?;
    let Some((terminal, prefix)) = names.split_last() else {
        return Ok(stream.data().to_vec());
    };
    let terminal = terminal.as_slice();
    let mut data =
        if !prefix.is_empty() && matches!(terminal, b"DCTDecode" | b"JPXDecode" | b"JBIG2Decode") {
            decode_prefix(document, dict, prefix, stream.data())?
        } else {
            stream.data().to_vec()
        };
    match terminal {
        // EOC is not whitespace, so anything after it before `EI` is separator.
        b"JPXDecode" => {
            let end = trim_whitespace_end(&data).len();
            data.truncate(end);
        }
        b"JBIG2Decode" => {
            if let Some(end) = jbig2_payload_end(&data) {
                data.truncate(end);
            }
        }
        _ => {}
    }
    Ok(data)
}

/// Whether `data` is a complete JPX payload (a raw codestream or JP2 container)
/// with its EOC marker, so an `EI` pair inside it cannot end the inline image.
pub(crate) fn jpx_complete(data: &[u8]) -> bool {
    let data = trim_whitespace_end(data);
    let signature = data.starts_with(b"\xFF\x4F\xFF\x51")
        || data.starts_with(b"\x00\x00\x00\x0C\x6A\x50\x20\x20");
    #[cfg(not(feature = "jpx"))]
    {
        signature && data.ends_with(&[0xFF, 0xD9])
    }
    #[cfg(feature = "jpx")]
    {
        if !signature || !data.ends_with(&[0xFF, 0xD9]) {
            return false;
        }
        hayro_jpeg2000::Image::new(data, &hayro_jpeg2000::DecodeSettings::default()).is_ok()
    }
}

/// Whether `data` is one complete sequence of JBIG2 segments for a page,
/// parsed to its exact end (including unknown-length immediate generic
/// regions), so a truncated candidate cannot be mistaken for a whole payload.
pub(crate) fn jbig2_complete(data: &[u8]) -> bool {
    jbig2_payload_end(data).is_some()
}

/// The offset just past the last JBIG2 segment of a page, leaving any
/// separator whitespace before `EI` out. Segment data itself may end in a byte
/// that is PDF whitespace, so only the parsed length distinguishes the two.
fn jbig2_payload_end(data: &[u8]) -> Option<usize> {
    let mut at = 0usize;
    let mut segments = 0usize;
    let mut page_information = false;
    loop {
        if at == data.len() {
            return (segments > 0 && page_information).then_some(at);
        }
        match jbig2_segment_end(data, at) {
            Some((next, segment_type)) => {
                segments += 1;
                page_information |= segment_type == 48;
                at = next;
                if segment_type == 51 {
                    let rest = data.get(at..)?;
                    return (page_information && trim_whitespace_end(rest).is_empty())
                        .then_some(at);
                }
            }
            None => {
                let rest = data.get(at..)?;
                return (segments > 0 && page_information && trim_whitespace_end(rest).is_empty())
                    .then_some(at);
            }
        }
    }
}

fn jbig2_segment_end(data: &[u8], start: usize) -> Option<(usize, u8)> {
    let segment_number = be_u32(data, start)?;
    let mut at = start.checked_add(4)?;
    let flags = *data.get(at)?;
    at = at.checked_add(1)?;
    let segment_type = flags & 0x3F;
    let page_association_long = flags & 0x40 != 0;
    let count_and_retention = *data.get(at)?;
    at = at.checked_add(1)?;
    let short_count = (count_and_retention >> 5) & 0x07;
    if short_count == 5 || short_count == 6 {
        return None;
    }
    let referred = if short_count < 7 {
        u32::from(short_count)
    } else {
        let rest = data.get(at..at.checked_add(3)?)?;
        at = at.checked_add(3)?;
        let count = (u32::from(count_and_retention & 0x1F) << 24)
            | (u32::from(rest[0]) << 16)
            | (u32::from(rest[1]) << 8)
            | u32::from(rest[2]);
        let retention = usize::try_from(count).ok()?.checked_add(1)?.div_ceil(8);
        at = at.checked_add(retention)?;
        data.get(..at)?;
        count
    };
    let number_size = if segment_number <= 256 {
        1usize
    } else if segment_number <= 65_536 {
        2
    } else {
        4
    };
    at = at
        .checked_add(usize::try_from(referred).ok()?.checked_mul(number_size)?)?
        .checked_add(if page_association_long { 4 } else { 1 })?;
    let data_length = be_u32(data, at)?;
    at = at.checked_add(4)?;
    if data_length != u32::MAX {
        let end = at.checked_add(usize::try_from(data_length).ok()?)?;
        return (end <= data.len()).then_some((end, segment_type));
    }
    if segment_type != 38 {
        return None;
    }
    // Immediate generic region with an unknown length (7.4.6.4): after 17
    // bytes and the region flags, the AT bytes precede the end marker
    // (`FF AC` for MMR 0, `00 00` for MMR 1) and the four-byte row count.
    let flags_at = at.checked_add(17)?;
    let region_flags = *data.get(flags_at)?;
    let uses_mmr = region_flags & 1 != 0;
    let at_bytes = if uses_mmr {
        0
    } else {
        match ((region_flags >> 1) & 0x03, region_flags & 0x10 != 0) {
            (0, false) => 8,
            (0, true) => 24,
            _ => 2,
        }
    };
    let marker = if uses_mmr { [0x00, 0x00] } else { [0xFF, 0xAC] };
    let mut scan = flags_at.checked_add(1)?.checked_add(at_bytes)?;
    while scan.checked_add(6)? <= data.len() {
        if data.get(scan..scan + 2) == Some(&marker[..]) {
            return Some((scan + 6, segment_type));
        }
        scan += 1;
    }
    None
}

fn be_u32(data: &[u8], at: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_be_bytes(bytes))
}

/// Whether an inline candidate ends at a complete JPX or JBIG2 payload,
/// unwinding any generic prefix filters first.
pub(crate) fn codec_candidate(
    document: &Document,
    dict: &Dictionary,
    jpx: bool,
    data: &[u8],
) -> bool {
    let Ok(names) = filter_names(dict) else {
        return false;
    };
    let Some((_, prefix)) = names.split_last() else {
        return false;
    };
    if prefix.is_empty() {
        return if jpx {
            jpx_complete(data)
        } else {
            jbig2_complete(data)
        };
    }
    let Ok(payload) = decode_prefix(document, dict, prefix, data) else {
        return false;
    };
    if jpx {
        jpx_complete(&payload)
    } else {
        jbig2_complete(&payload)
    }
}

fn decode_prefix(
    document: &Document,
    dict: &Dictionary,
    prefix: &[Vec<u8>],
    data: &[u8],
) -> crate::Result<Vec<u8>> {
    let parms = dict.get(b"DecodeParms");
    let mut chain = Vec::with_capacity(prefix.len());
    for (index, name) in prefix.iter().enumerate() {
        chain.push(pdf2::FilterSpec {
            filter: pdf2::Filter::from_name(name)?,
            parms: decode_parms_at(parms, index)?,
        });
    }
    pdf2::filter::decode_chain_with_limit(data, &chain, document.decoded_limit())
}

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
