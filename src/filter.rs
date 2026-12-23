//! Stream filters (§7.4): Flate, LZW, ASCIIHex, ASCII85, RunLength and the
//! predictor functions that Flate/LZW payloads may be wrapped in.
//!
//! Decoding is pure: [`decode_chain`] takes bytes and returns bytes; indirect
//! `/Filter`, `/DecodeParms` and `/Length` entries are resolved by [`crate::Document`].

mod chain;
mod tiff;
use alloc::vec;
use alloc::vec::Vec;

use miniz_oxide::DataFormat;
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::inflate_flags;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress};
#[cfg(not(feature = "std"))]
use miniz_oxide::inflate::stream::{InflateState, inflate};
#[cfg(not(feature = "std"))]
use miniz_oxide::{MZFlush, MZStatus};

use crate::error::{Error, Result};
use crate::lexer::{hex_value, is_whitespace};
use crate::object::{Dictionary, Object, Stream};

/// A filter named by `/Filter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// `/FlateDecode` — zlib-wrapped DEFLATE.
    FlateDecode,
    /// `/LZWDecode` — LZW with variable code width.
    LzwDecode,
    /// `/ASCIIHexDecode` — hex digits, `>` terminates.
    AsciiHexDecode,
    /// `/ASCII85Decode` — base-85, `~>` terminates.
    Ascii85Decode,
    /// `/RunLengthDecode` — literal and repeat runs.
    RunLengthDecode,
}

impl Filter {
    /// Map a `/Filter` name to a filter.
    pub fn from_name(name: &[u8]) -> Result<Self> {
        match name {
            b"FlateDecode" | b"Fl" => Ok(Self::FlateDecode),
            b"LZWDecode" | b"LZW" => Ok(Self::LzwDecode),
            b"ASCIIHexDecode" | b"AHx" => Ok(Self::AsciiHexDecode),
            b"ASCII85Decode" | b"A85" => Ok(Self::Ascii85Decode),
            b"RunLengthDecode" | b"RL" => Ok(Self::RunLengthDecode),
            other => Err(Error::Malformed {
                what: match other {
                    b"CCITTFaxDecode" | b"DCTDecode" | b"JPXDecode" | b"JBIG2Decode" => {
                        "image filters are out of scope"
                    }
                    b"Crypt" => "the /Crypt filter is Q9's job",
                    _ => "unknown /Filter name",
                },
                offset: None,
            }),
        }
    }

    /// The canonical `/Filter` name.
    pub fn name(self) -> &'static str {
        match self {
            Self::FlateDecode => "FlateDecode",
            Self::LzwDecode => "LZWDecode",
            Self::AsciiHexDecode => "ASCIIHexDecode",
            Self::Ascii85Decode => "ASCII85Decode",
            Self::RunLengthDecode => "RunLengthDecode",
        }
    }
}

/// One entry of the filter chain: the filter plus its `/DecodeParms`.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterSpec {
    /// The filter to apply.
    pub filter: Filter,
    /// The dictionary from `/DecodeParms` for this filter, if any.
    pub parms: Option<Dictionary>,
}

impl FilterSpec {
    /// Read `/Filter` and `/DecodeParms` from a stream dictionary.
    ///
    /// Only direct values are followed; an indirect `/Filter` or
    /// `/DecodeParms` needs [`crate::Document::decode_stream`] to resolve it
    /// first.
    pub fn from_dict(dict: &Dictionary) -> Result<Vec<Self>> {
        let filters = match dict.get(b"Filter") {
            None | Some(Object::Null) => return Ok(Vec::new()),
            Some(Object::Name(name)) => vec![Filter::from_name(name)?],
            Some(Object::Array(items)) => {
                if items.len() > MAX_FILTER_CHAIN {
                    return Err(Error::TooMany {
                        what: "/Filter entries",
                        limit: MAX_FILTER_CHAIN,
                    });
                }
                items
                    .iter()
                    .map(|item| match item {
                        Object::Name(name) => Filter::from_name(name),
                        _ => Err(Error::Malformed {
                            what: "/Filter array entries must be names",
                            offset: None,
                        }),
                    })
                    .collect::<Result<Vec<_>>>()?
            }
            Some(Object::Reference(_)) => {
                return Err(Error::Malformed {
                    what: "indirect /Filter needs the document",
                    offset: None,
                });
            }
            Some(_) => {
                return Err(Error::Malformed {
                    what: "/Filter must be a name or an array of names",
                    offset: None,
                });
            }
        };
        let mut parms = match dict.get(b"DecodeParms") {
            None | Some(Object::Null) => Vec::new(),
            Some(Object::Dictionary(parms)) => vec![Some(parms.clone())],
            Some(Object::Array(items)) => {
                if items.len() > MAX_FILTER_CHAIN {
                    return Err(Error::TooMany {
                        what: "/DecodeParms entries",
                        limit: MAX_FILTER_CHAIN,
                    });
                }
                items
                    .iter()
                    .map(|item| match item {
                        Object::Null => Ok(None),
                        Object::Dictionary(parms) => Ok(Some(parms.clone())),
                        _ => Err(Error::Malformed {
                            what: "/DecodeParms array entries must be dictionaries or null",
                            offset: None,
                        }),
                    })
                    .collect::<Result<Vec<_>>>()?
            }
            Some(Object::Reference(_)) => {
                return Err(Error::Malformed {
                    what: "indirect /DecodeParms needs the document",
                    offset: None,
                });
            }
            Some(_) => {
                return Err(Error::Malformed {
                    what: "/DecodeParms must be a dictionary or an array",
                    offset: None,
                });
            }
        };
        let mut specs = Vec::with_capacity(filters.len());
        for (index, filter) in filters.into_iter().enumerate() {
            specs.push(FilterSpec {
                filter,
                parms: parms.get_mut(index).and_then(Option::take),
            });
        }
        Ok(specs)
    }
}

/// The most bytes one stream may decode to, unless a document sets another
/// budget ([`crate::Document::set_decoded_limit`]).
///
/// 256 MiB, chosen to match mupdf's `FZ_STORE_DEFAULT` rather than invented: real
/// files are orders of magnitude below it, and a decompression bomb is orders of
/// magnitude above. Without a cap a 1 MiB file expands to a gigabyte (measured:
/// 0.43 s into 1 073 741 824 bytes), a denial of service in a browser tab.
pub const DEFAULT_DECODE_LIMIT: usize = 256 << 20;

/// Most filters one stream chain may name. Real files use one or two; bounding the array stops a
/// tiny stream from asking for an unbounded sequence of decoders.
pub(crate) const MAX_FILTER_CHAIN: usize = 64;

/// Apply a filter chain in order: the first `/Filter` is the outermost.
pub fn decode_chain(data: &[u8], chain: &[FilterSpec]) -> Result<Vec<u8>> {
    decode_chain_with_limit(data, chain, DEFAULT_DECODE_LIMIT)
}

/// Apply a filter chain with an explicit byte budget on its output.
pub fn decode_chain_with_limit(data: &[u8], chain: &[FilterSpec], limit: usize) -> Result<Vec<u8>> {
    chain::with_limit(data, chain, limit)
}

/// Apply one filter, then its predictor when the filter has one.
pub fn decode_filter(filter: Filter, data: &[u8], parms: Option<&Dictionary>) -> Result<Vec<u8>> {
    decode_filter_with_limit(filter, data, parms, DEFAULT_DECODE_LIMIT)
}

/// Apply one filter under a byte budget, then its predictor under the same one.
///
/// Flate, LZW and RunLength are capped while decoding; ASCII filters expand
/// by a bounded factor and are checked once they return.
pub fn decode_filter_with_limit(
    filter: Filter,
    data: &[u8],
    parms: Option<&Dictionary>,
    limit: usize,
) -> Result<Vec<u8>> {
    let decoded = match filter {
        Filter::FlateDecode => flate_decode(data, limit)?,
        Filter::LzwDecode => lzw_decode(data, early_change(parms)?, limit)?,
        Filter::AsciiHexDecode => ascii_hex_decode(data)?,
        Filter::Ascii85Decode => ascii85_decode(data)?,
        Filter::RunLengthDecode => run_length_decode(data, limit)?,
    };
    if decoded.len() > limit {
        return Err(Error::Limit {
            what: filter.name(),
            limit,
        });
    }
    match filter {
        Filter::FlateDecode | Filter::LzwDecode => {
            let predictor = Predictor::from_dict(parms)?;
            let expanded = apply_predictor(&decoded, predictor)?;
            if expanded.len() > limit {
                return Err(Error::Limit {
                    what: filter.name(),
                    limit,
                });
            }
            Ok(expanded)
        }
        _ => Ok(decoded),
    }
}

/// `/CCITTFaxDecode`: the parameters live in `/DecodeParms` (7.4.6).
pub(crate) fn fax_decode(data: &[u8], parms: Option<&Dictionary>, limit: usize) -> Result<Vec<u8>> {
    let mut params = crate::fax::Params::default();
    if let Some(dict) = parms {
        if let Some(k) = dict.get(b"K").and_then(Object::as_integer) {
            params.k = k;
        }
        // `/Columns` and `/Rows` size the per-line buffers in `fax::decode`
        // before any decoded output is checked; `fax_params::validate` bounds
        // them there for every caller, not just the dictionary path.
        if let Some(columns) = dict.get(b"Columns").and_then(Object::as_integer) {
            params.columns = u32::try_from(columns)
                .map_err(|_| Error::malformed("fax /Columns must not be negative"))?;
        }
        if let Some(rows) = dict.get(b"Rows").and_then(Object::as_integer) {
            params.rows = u32::try_from(rows)
                .map_err(|_| Error::malformed("fax /Rows must not be negative"))?;
        }
        params.end_of_line = flag(dict, b"EndOfLine");
        params.encoded_byte_align = flag(dict, b"EncodedByteAlign");
        params.end_of_block = match dict.get(b"EndOfBlock") {
            Some(Object::Boolean(value)) => *value,
            _ => true,
        };
        params.black_is_1 = flag(dict, b"BlackIs1");
    }
    crate::fax::decode(data, &params, limit)
}

fn flag(dict: &Dictionary, key: &[u8]) -> bool {
    matches!(dict.get(key), Some(Object::Boolean(true)))
}

impl Stream {
    /// Decode this stream's payload with its own `/Filter` and `/DecodeParms`.
    ///
    /// Fails when either entry is indirect — use
    /// [`crate::Document::decode_stream`] for that case.
    pub fn decode(&self) -> Result<Vec<u8>> {
        let chain = FilterSpec::from_dict(self.dict())?;
        decode_chain(self.data(), &chain)
    }
}

/// `/DecodeParms` predictor settings, with the defaults from §7.4.4.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Predictor {
    /// 1 = none, 2 = TIFF, 10–15 = PNG filters.
    pub predictor: u8,
    /// Colour components per pixel, default 1.
    pub colors: u8,
    /// Bits per component, default 8.
    pub bits_per_component: u8,
    /// Bytes per row divided by the pixel size, default 1.
    pub columns: u16,
}

impl Default for Predictor {
    fn default() -> Self {
        Self {
            predictor: 1,
            colors: 1,
            bits_per_component: 8,
            columns: 1,
        }
    }
}

impl Predictor {
    /// Read predictor settings from a `/DecodeParms` dictionary.
    pub fn from_dict(parms: Option<&Dictionary>) -> Result<Self> {
        let Some(parms) = parms else {
            return Ok(Self::default());
        };
        let mut predictor = Self::default();
        if let Some(Object::Integer(value)) = parms.get(b"Predictor") {
            predictor.predictor = u8::try_from(*value).map_err(|_| Error::Malformed {
                what: "/Predictor out of range",
                offset: None,
            })?;
        }
        if let Some(Object::Integer(value)) = parms.get(b"Colors") {
            predictor.colors = u8::try_from(*value).map_err(|_| Error::Malformed {
                what: "/Colors out of range",
                offset: None,
            })?;
        }
        if let Some(Object::Integer(value)) = parms.get(b"BitsPerComponent") {
            predictor.bits_per_component = u8::try_from(*value).map_err(|_| Error::Malformed {
                what: "/BitsPerComponent out of range",
                offset: None,
            })?;
        }
        if let Some(Object::Integer(value)) = parms.get(b"Columns") {
            predictor.columns = u16::try_from(*value).map_err(|_| Error::Malformed {
                what: "/Columns out of range",
                offset: None,
            })?;
        }
        // The predictor allocates two row buffers of `columns * colors *
        // bits / 8` bytes each before any decoded output is checked, and
        // `/Columns` (≤ 65535) · `/Colors` (≤ 255) · `/BitsPerComponent` (≤
        // 255) can reach ~500 MB per buffer — gigabytes from a tiny stream,
        // bypassing [`DEFAULT_DECODE_LIMIT`]. A single scanline is never this
        // wide; refuse an implausible row before the buffers are allocated.
        let row_bits = (predictor.columns as usize)
            * (predictor.colors as usize)
            * (predictor.bits_per_component as usize);
        if row_bits.div_ceil(8) > MAX_PREDICTOR_ROW_BYTES {
            return Err(Error::Malformed {
                what: "a predictor row wider than any real image",
                offset: None,
            });
        }
        Ok(predictor)
    }
}

/// The largest predictor row a real image needs, in bytes. Two row buffers of
/// this size are ~16 MiB, far above any scanned page but bounded.
const MAX_PREDICTOR_ROW_BYTES: usize = 8 << 20;

fn flate_decode(data: &[u8], limit: usize) -> Result<Vec<u8>> {
    // PDF Flate streams are zlib-wrapped, but some writers emit raw DEFLATE.
    //
    // `fdeflate` decodes the zlib case about twice as fast as `miniz_oxide` on
    // scanned page data (704 MB/s against 360 on a packed-RGB scan, measured
    // 2026-12-14), which is the shape most of a Flate-heavy page's time is:
    // the pixels, not the syntax. It is not a `no_std` crate (its compressor
    // wants `std::io`), so the `alloc` build keeps `miniz_oxide` for this
    // attempt, as does any stream below `FDEFLATE_MIN_INPUT`. Both builds share
    // the raw-DEFLATE fallback below.
    #[cfg(feature = "std")]
    let zlib = if data.len() >= FDEFLATE_MIN_INPUT {
        fdeflate_capped(data, limit)
    } else {
        inflate_capped(data, DataFormat::Zlib, limit)
    };
    #[cfg(not(feature = "std"))]
    let zlib = inflate_capped(data, DataFormat::Zlib, limit);
    match zlib {
        Ok(out) => return Ok(out),
        // A budget failure is final: retrying the same bytes as raw DEFLATE
        // would double the work and then report the wrong reason.
        Err(Error::Limit { limit, .. }) => {
            return Err(Error::Limit {
                what: "a Flate stream",
                limit,
            });
        }
        Err(_) => {}
    }
    match inflate_capped(data, DataFormat::Raw, limit) {
        Ok(out) => Ok(out),
        Err(Error::Limit { limit, .. }) => Err(Error::Limit {
            what: "a Flate stream",
            limit,
        }),
        Err(_) => Err(Error::Malformed {
            what: "FlateDecode payload",
            offset: None,
        }),
    }
}

/// The input size below which `miniz_oxide` inflates instead of `fdeflate`.
///
/// `fdeflate`'s decompressor allocates its Huffman tables — tens of kilobytes — before it decodes a
/// byte, which is worth that state on a stream with bulk behind it and not on the few-hundred-byte
/// content stream of a one-page document, where the state would be larger than the whole decoded
/// output and the benchmark's allocation metric would call it a regression. Both decoders produce
/// the same bytes; only the cost model differs.
#[cfg(feature = "std")]
const FDEFLATE_MIN_INPUT: usize = 16 << 10;

/// Inflate a zlib stream with `fdeflate`, refusing output past `limit`.
///
/// The crate's bounded decoder is the right entry point because its back
/// references address the output buffer itself: a chunk-at-a-time loop would
/// lose the 32 KiB of history a scan's stream reaches back into. What it does
/// not do is release the capacity it grew, so a few-hundred-byte content stream
/// would keep a 32 KiB buffer and the benchmark's allocation bytes would say a
/// one-page document costs three times what it did. Narrowing a small buffer
/// costs one memcpy of at most 64 KiB; a decoded scan is left alone, because
/// copying megabytes back through the allocator would cost more than the slack.
#[cfg(feature = "std")]
fn fdeflate_capped(data: &[u8], limit: usize) -> Result<Vec<u8>> {
    let out = match fdeflate::decompress_to_vec_bounded(data, limit) {
        Ok(out) => out,
        Err(fdeflate::BoundedDecompressionError::OutputTooLarge { .. }) => {
            return Err(Error::Limit {
                what: "a Flate stream",
                limit,
            });
        }
        Err(fdeflate::BoundedDecompressionError::DecompressionError { .. }) => {
            return Err(Error::Malformed {
                what: "FlateDecode payload",
                offset: None,
            });
        }
    };
    if out.len() > SMALL_DECODE_BYTES || out.capacity() <= out.len() + 1024 {
        return Ok(out);
    }
    // A small buffer whose capacity outlives it by a multiple: narrow it.
    let mut out = out;
    out.shrink_to_fit();
    Ok(out)
}

/// The decoded size under which a buffer is narrowed after inflating.
#[cfg(feature = "std")]
const SMALL_DECODE_BYTES: usize = 64 * 1024;

/// Inflate with an output budget, stopping as soon as it is passed.
///
/// This is the part that makes a bomb harmless: `decompress_to_vec` grows a
/// vector until the stream ends, so the budget would only be checked after a
/// gigabyte had already been allocated.
fn inflate_capped(data: &[u8], format: DataFormat, limit: usize) -> Result<Vec<u8>> {
    let mut state = DecompressorOxide::default();
    // Reserve what the input implies (zlib rarely beats 1:4 on real streams).
    // A non-wrapping output buffer lets miniz address history in the Vec
    // directly: it needs only the decompressor state, not the 32 KiB window
    // and streaming state that cost more than the small streams it inflates.
    let mut capacity = limit.min(data.len().saturating_mul(4).max(64)).max(1);
    let mut out: Vec<u8> = vec![0; capacity];
    let mut out_pos = 0usize;
    let mut input = data;
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF
        | if matches!(format, DataFormat::Zlib) {
            inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER
        } else {
            0
        };
    loop {
        let (status, consumed, written) = decompress(&mut state, input, &mut out, out_pos, flags);
        out_pos += written;
        if out_pos > limit {
            return Err(Error::Limit {
                what: "a Flate stream",
                limit,
            });
        }
        match status {
            TINFLStatus::Done => {
                out.truncate(out_pos);
                return Ok(out);
            }
            TINFLStatus::HasMoreOutput => {
                if consumed > input.len() {
                    return Err(Error::Malformed {
                        what: "FlateDecode payload",
                        offset: None,
                    });
                }
                input = &input[consumed..];
                if out_pos >= limit {
                    return Err(Error::Limit {
                        what: "a Flate stream",
                        limit,
                    });
                }
                let new_capacity = capacity.saturating_mul(2).min(limit);
                if new_capacity <= capacity {
                    return Err(Error::Limit {
                        what: "a Flate stream",
                        limit,
                    });
                }
                capacity = new_capacity;
                out.resize(capacity, 0);
            }
            _ => {
                return Err(Error::Malformed {
                    what: "FlateDecode payload",
                    offset: None,
                });
            }
        }
    }
}

fn early_change(parms: Option<&Dictionary>) -> Result<bool> {
    match parms.and_then(|parms| parms.get(b"EarlyChange")) {
        None => Ok(true),
        Some(Object::Integer(0)) => Ok(false),
        Some(Object::Integer(1)) => Ok(true),
        Some(_) => Err(Error::Malformed {
            what: "/EarlyChange must be 0 or 1",
            offset: None,
        }),
    }
}

fn ascii_hex_decode(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut high: Option<u8> = None;
    for (offset, &byte) in data.iter().enumerate() {
        if byte == b'>' {
            break;
        }
        if is_whitespace(byte) {
            continue;
        }
        let value = hex_value(byte).ok_or(Error::UnexpectedByte {
            byte,
            offset,
            what: "ASCIIHexDecode payload",
        })?;
        match high.take() {
            Some(high) => out.push((high << 4) | value),
            None => high = Some(value),
        }
    }
    if let Some(high) = high {
        // An odd final digit is the high nibble of a byte padded with 0.
        out.push(high << 4);
    }
    Ok(out)
}

fn ascii85_decode(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut group = [0_u8; 5];
    let mut count = 0;
    let start = if data.starts_with(b"<~") { 2 } else { 0 };
    let mut offset = start;
    while offset < data.len() {
        // Most of a real stream is five plain digits in a row: hand a whole
        // group to the group decoder instead of taking the per-byte machine.
        if count == 0
            && offset + 5 <= data.len()
            && data[offset..offset + 5]
                .iter()
                .all(|byte| (b'!'..=b'u').contains(byte))
        {
            let bytes = &data[offset..offset + 5];
            let group = [
                bytes[0] - b'!',
                bytes[1] - b'!',
                bytes[2] - b'!',
                bytes[3] - b'!',
                bytes[4] - b'!',
            ];
            push_ascii85_group(&mut out, &group, 4)?;
            offset += 5;
            continue;
        }
        let byte = data[offset];
        offset += 1;
        if byte == b'~' {
            break;
        }
        if is_whitespace(byte) {
            continue;
        }
        if byte == b'z' {
            if count != 0 {
                return Err(Error::Malformed {
                    what: "ASCII85Decode `z` inside a group",
                    offset: None,
                });
            }
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        if !(b'!'..=b'u').contains(&byte) {
            return Err(Error::UnexpectedByte {
                byte,
                offset: offset - 1,
                what: "ASCII85Decode payload",
            });
        }
        group[count] = byte - b'!';
        count += 1;
        if count == 5 {
            push_ascii85_group(&mut out, &group, 4)?;
            count = 0;
        }
    }
    if count > 0 {
        if count == 1 {
            return Err(Error::Malformed {
                what: "ASCII85Decode final group of one character",
                offset: None,
            });
        }
        for slot in group.iter_mut().skip(count) {
            *slot = 84; // `u`, the largest digit, pads the group
        }
        push_ascii85_group(&mut out, &group, count - 1)?;
    }
    Ok(out)
}

fn push_ascii85_group(out: &mut Vec<u8>, group: &[u8; 5], emit: usize) -> Result<()> {
    let mut value = 0_u64;
    for &digit in group {
        value = value * 85 + u64::from(digit);
    }
    let value = u32::try_from(value).map_err(|_| Error::Malformed {
        what: "ASCII85Decode group overflows 32 bits",
        offset: None,
    })?;
    out.extend_from_slice(&value.to_be_bytes()[..emit]);
    Ok(())
}

fn run_length_decode(data: &[u8], limit: usize) -> Result<Vec<u8>> {
    let what = "a RunLengthDecode stream";
    let mut out = Vec::new();
    let mut offset = 0;
    while offset < data.len() {
        let length = data[offset];
        offset += 1;
        match length {
            // 128 ends the data.
            128 => break,
            // A length up to 127 is followed by that many plus one literal bytes.
            0..=127 => {
                let count = usize::from(length) + 1;
                let chunk = data
                    .get(offset..offset + count)
                    .ok_or(Error::unexpected_eof("RunLengthDecode literal run"))?;
                if out.len().checked_add(count).is_none_or(|end| end > limit) {
                    return Err(Error::Limit { what, limit });
                }
                out.extend_from_slice(chunk);
                offset += count;
            }
            // 129–255 repeats the next byte 257 minus the length times.
            _ => {
                let byte = *data
                    .get(offset)
                    .ok_or(Error::unexpected_eof("RunLengthDecode repeat run"))?;
                offset += 1;
                let count = 257 - usize::from(length);
                if out.len().checked_add(count).is_none_or(|end| end > limit) {
                    return Err(Error::Limit { what, limit });
                }
                out.resize(out.len() + count, byte);
            }
        }
    }
    Ok(out)
}

const LZW_CLEAR: u16 = 256;
const LZW_EOD: u16 = 257;
const LZW_MAX_CODE: usize = 4096;

/// Decompress an LZW stream with a prefix/suffix trie in fixed arrays: each
/// code walks its chain straight into the output, allocating nothing per code.
fn lzw_decode(data: &[u8], early_change: bool, limit: usize) -> Result<Vec<u8>> {
    const WHAT: &str = "an LZW stream";
    const ROOT: u16 = u16::MAX;
    let mut out = Vec::new();
    let mut prefix = [ROOT; LZW_MAX_CODE];
    let mut suffix = [0_u8; LZW_MAX_CODE];
    let mut first = [0_u8; LZW_MAX_CODE];
    let mut length = [1_u16; LZW_MAX_CODE];
    for code in 0..=u16::from(u8::MAX) {
        let index = usize::from(code);
        suffix[index] = code as u8;
        first[index] = code as u8;
    }
    let mut table_len = 258_u16;
    let mut code_width = 9_u8;
    let mut previous: Option<u16> = None;
    let mut bit = 0_usize;
    while let Some(code) = read_lzw_code(data, &mut bit, code_width) {
        if code == LZW_EOD {
            break;
        }
        if code == LZW_CLEAR {
            table_len = 258;
            code_width = 9;
            previous = None;
            continue;
        }
        // The one-code-ahead case names the entry about to be added: the
        // previous sequence plus its own first byte.
        let (entry, extra) = if code < table_len {
            (code, None)
        } else if code == table_len {
            match previous {
                Some(previous) => (previous, Some(first[usize::from(previous)])),
                None => {
                    return Err(Error::Malformed {
                        what: "LZWDecode code without a base sequence",
                        offset: None,
                    });
                }
            }
        } else {
            return Err(Error::Malformed {
                what: "LZWDecode code out of range",
                offset: None,
            });
        };
        let count = usize::from(length[usize::from(entry)]) + usize::from(extra.is_some());
        // LZW can expand far past [`DEFAULT_DECODE_LIMIT`] from a small stream
        // once the dictionary saturates, and the caller only checks the length
        // after this returns. Cap the output mid-decode so peak memory stays
        // bounded, the way `inflate_capped` does for Flate.
        let end = out.len() + count;
        if end > limit {
            return Err(Error::Limit { what: WHAT, limit });
        }
        let start = out.len();
        out.resize(end, 0);
        let mut at = end;
        if let Some(byte) = extra {
            at -= 1;
            out[at] = byte;
        }
        let mut current = entry;
        while at > start {
            let index = usize::from(current);
            at -= 1;
            out[at] = suffix[index];
            current = prefix[index];
        }
        let first_symbol = first[usize::from(entry)];
        if let Some(previous) = previous
            && table_len < LZW_MAX_CODE as u16
        {
            let slot = usize::from(table_len);
            prefix[slot] = previous;
            suffix[slot] = first_symbol;
            length[slot] = length[usize::from(previous)] + 1;
            first[slot] = first[usize::from(previous)];
            table_len += 1;
            if usize::from(table_len) + usize::from(early_change) == 512 {
                code_width = 10;
            } else if usize::from(table_len) + usize::from(early_change) == 1024 {
                code_width = 11;
            } else if usize::from(table_len) + usize::from(early_change) == 2048 {
                code_width = 12;
            }
        }
        previous = Some(code);
    }
    Ok(out)
}

fn read_lzw_code(data: &[u8], bit: &mut usize, width: u8) -> Option<u16> {
    let width = usize::from(width);
    if *bit + width > data.len() * 8 {
        return None;
    }
    let byte = *bit / 8;
    let skip = *bit % 8;
    let next = |offset: usize| data.get(byte + offset).copied().map_or(0_u32, u32::from);
    let window = (next(0) << 16) | (next(1) << 8) | next(2);
    let value = ((window >> (24 - skip - width)) & ((1_u32 << width) - 1)) as u16;
    *bit += width;
    Some(value)
}

fn apply_predictor(data: &[u8], predictor: Predictor) -> Result<Vec<u8>> {
    match predictor.predictor {
        1 => Ok(data.to_vec()),
        2 => tiff_predictor(data, predictor),
        10..=15 => png_predictor(data, predictor),
        _ => Err(Error::Malformed {
            what: "unsupported /Predictor",
            offset: None,
        }),
    }
}

fn png_predictor(data: &[u8], predictor: Predictor) -> Result<Vec<u8>> {
    let colors = usize::from(predictor.colors.max(1));
    let bits = usize::from(predictor.bits_per_component.max(1));
    let columns = usize::from(predictor.columns.max(1));
    let bpp = (colors * bits).div_ceil(8);
    let row_bytes = (columns * colors * bits).div_ceil(8);
    let mut out = Vec::with_capacity(data.len());
    // Two row buffers alternate: `current` is written while `previous` is read,
    // then they swap, so no row is allocated per scanline. Each filter is one
    // specialised routine shared with the streaming decoder.
    let mut previous = vec![0_u8; row_bytes];
    let mut current = vec![0_u8; row_bytes];
    let mut offset = 0;
    while offset < data.len() {
        let filter = data[offset];
        offset += 1;
        let row = data
            .get(offset..offset + row_bytes)
            .ok_or(Error::unexpected_eof("PNG predictor row"))?;
        offset += row_bytes;
        reconstruct_png_row(filter, row, &previous, bpp, &mut current)?;
        out.extend_from_slice(&current);
        // Alternate the two row buffers without a per-row allocation: `current`
        // becomes the next `previous`, and the old `previous` is reused as the
        // next `current`. `core::mem::swap` keeps this `no_std`-clean.
        core::mem::swap(&mut previous, &mut current);
    }
    Ok(out)
}

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let left = i32::from(left);
    let up = i32::from(up);
    let up_left = i32::from(up_left);
    let prediction = left + up - up_left;
    let distance_left = (prediction - left).abs();
    let distance_up = (prediction - up).abs();
    let distance_up_left = (prediction - up_left).abs();
    if distance_left <= distance_up && distance_left <= distance_up_left {
        left as u8
    } else if distance_up <= distance_up_left {
        up as u8
    } else {
        up_left as u8
    }
}

fn tiff_predictor(data: &[u8], predictor: Predictor) -> Result<Vec<u8>> {
    let colors = usize::from(predictor.colors.max(1));
    let columns = usize::from(predictor.columns.max(1));
    let bits = predictor.bits_per_component;
    let row_bytes = tiff::row_bytes(columns, colors, bits)?;
    let mut out = data.to_vec();
    for row in out.chunks_mut(row_bytes) {
        tiff::difference_row(row, columns, colors, bits)?;
    }
    Ok(out)
}

/// Undo the TIFF horizontal differencing on one row in place (`/Predictor 2`):
/// each byte adds the byte `colors` before it.
///
/// The single-component case is the common one for scanned grey pages and
/// soft masks — hundreds of megabytes of a scroll — and is a serial prefix sum
/// per byte. Eight bytes at a time are prefix-summed in `u64` registers
/// instead: even and odd bytes go into separate 16-bit lanes (wide enough that
/// no sum can carry into its neighbour), each lane prefix is two shifts and two
/// adds, then the lanes are masked back to bytes and interleaved.
fn horizontal_difference_in_place(row: &mut [u8], colors: usize) {
    match colors {
        1 => {
            let mut carry = 0_u32;
            let mut index = 0;
            while index + 8 <= row.len() {
                let block = u64::from_le_bytes(row[index..index + 8].try_into().unwrap());
                let even = block & 0x00FF_00FF_00FF_00FF;
                let odd = (block >> 8) & 0x00FF_00FF_00FF_00FF;
                let mut even = even;
                even = even.wrapping_add(even << 16);
                even = even.wrapping_add(even << 32);
                let mut odd = odd;
                odd = odd.wrapping_add(odd << 16);
                odd = odd.wrapping_add(odd << 32);
                let carry_lanes = u64::from(carry) * 0x0001_0001_0001_0001;
                // Even byte 2k sums the even bytes through k and the odd bytes
                // before it; odd byte 2k+1 sums both through k.
                let even_result = even.wrapping_add(odd << 16).wrapping_add(carry_lanes);
                let odd_result = even.wrapping_add(odd).wrapping_add(carry_lanes);
                let packed = (even_result & 0x00FF_00FF_00FF_00FF)
                    | ((odd_result & 0x00FF_00FF_00FF_00FF) << 8);
                row[index..index + 8].copy_from_slice(&packed.to_le_bytes());
                carry = ((odd_result >> 48) & 0xFF) as u32;
                index += 8;
            }
            let mut acc = carry as u8;
            for byte in &mut row[index..] {
                acc = byte.wrapping_add(acc);
                *byte = acc;
            }
        }
        3 => {
            let (pixels, rest) = row.as_chunks_mut::<3>();
            let (mut a, mut b, mut c) = (0_u8, 0_u8, 0_u8);
            for pixel in pixels {
                a = pixel[0].wrapping_add(a);
                b = pixel[1].wrapping_add(b);
                c = pixel[2].wrapping_add(c);
                pixel[0] = a;
                pixel[1] = b;
                pixel[2] = c;
            }
            let mut previous = [a, b, c];
            for (slot, byte) in rest.iter_mut().enumerate() {
                let channel = slot % 3;
                previous[channel] = byte.wrapping_add(previous[channel]);
                *byte = previous[channel];
            }
        }
        4 => {
            let (pixels, rest) = row.as_chunks_mut::<4>();
            let (mut a, mut b, mut c, mut d) = (0_u8, 0_u8, 0_u8, 0_u8);
            for pixel in pixels {
                a = pixel[0].wrapping_add(a);
                b = pixel[1].wrapping_add(b);
                c = pixel[2].wrapping_add(c);
                d = pixel[3].wrapping_add(d);
                pixel[0] = a;
                pixel[1] = b;
                pixel[2] = c;
                pixel[3] = d;
            }
            let mut previous = [a, b, c, d];
            for (slot, byte) in rest.iter_mut().enumerate() {
                let channel = slot % 4;
                previous[channel] = byte.wrapping_add(previous[channel]);
                *byte = previous[channel];
            }
        }
        _ => {
            for index in colors..row.len() {
                row[index] = row[index].wrapping_add(row[index - colors]);
            }
        }
    }
}

/// Reconstruct one PNG-predictor row: `filter` is the row's tag, `row` the
/// encoded samples after it, `previous` the row above (all `out.len()` bytes).
///
/// Shared by the whole-image and streaming decoder so the two cannot drift;
/// the per-channel-chunk variants replace a bound-checked byte loop with one
/// that walks fixed-size pixels, which is what makes a scanned page's predictor
/// pass fast enough to sit beside the inflate rather than after it.
fn reconstruct_png_row(
    filter: u8,
    row: &[u8],
    previous: &[u8],
    bpp: usize,
    out: &mut [u8],
) -> Result<()> {
    let row_bytes = out.len();
    match filter {
        0 => out.copy_from_slice(row),
        1 => match bpp {
            1 => {
                let mut acc = 0_u8;
                for (byte, &encoded) in out.iter_mut().zip(row) {
                    acc = encoded.wrapping_add(acc);
                    *byte = acc;
                }
            }
            3 => sub_pixels::<3>(row, out),
            4 => sub_pixels::<4>(row, out),
            _ => {
                let head = bpp.min(row_bytes);
                out[..head].copy_from_slice(&row[..head]);
                for index in head..row_bytes {
                    out[index] = row[index].wrapping_add(out[index - bpp]);
                }
            }
        },
        2 => {
            for (byte, (&encoded, &up)) in out.iter_mut().zip(row.iter().zip(previous)) {
                *byte = encoded.wrapping_add(up);
            }
        }
        3 => match bpp {
            1 => {
                let mut left = 0_u8;
                for (byte, (&encoded, &up)) in out.iter_mut().zip(row.iter().zip(previous)) {
                    left = encoded.wrapping_add(((u16::from(left) + u16::from(up)) / 2) as u8);
                    *byte = left;
                }
            }
            3 => average_pixels::<3>(row, previous, out),
            4 => average_pixels::<4>(row, previous, out),
            _ => {
                for index in 0..bpp.min(row_bytes) {
                    out[index] = row[index].wrapping_add(previous[index] / 2);
                }
                for index in bpp..row_bytes {
                    let left = out[index - bpp];
                    let up = previous[index];
                    out[index] =
                        row[index].wrapping_add(((u16::from(left) + u16::from(up)) / 2) as u8);
                }
            }
        },
        4 => match bpp {
            3 => paeth_pixels::<3>(row, previous, out),
            4 => paeth_pixels::<4>(row, previous, out),
            _ => {
                for index in 0..bpp.min(row_bytes) {
                    out[index] = row[index].wrapping_add(paeth(0, previous[index], 0));
                }
                for index in bpp..row_bytes {
                    let left = out[index - bpp];
                    let up = previous[index];
                    let up_left = previous[index - bpp];
                    out[index] = row[index].wrapping_add(paeth(left, up, up_left));
                }
            }
        },
        _ => {
            return Err(Error::Malformed {
                what: "PNG predictor row filter must be 0–4",
                offset: None,
            });
        }
    }
    Ok(())
}

/// PNG filter 1 over fixed-size pixels: each byte adds the same channel of the
/// previous pixel (`bpp` bytes back), which is `N` independent running sums.
fn sub_pixels<const N: usize>(row: &[u8], out: &mut [u8]) {
    let (encoded, encoded_rest) = row.as_chunks::<N>();
    let (decoded, decoded_rest) = out.as_chunks_mut::<N>();
    let mut previous = [0_u8; N];
    for (source, target) in encoded.iter().zip(decoded.iter_mut()) {
        for slot in 0..N {
            previous[slot] = source[slot].wrapping_add(previous[slot]);
            target[slot] = previous[slot];
        }
    }
    for (slot, (&byte, target)) in encoded_rest.iter().zip(decoded_rest.iter_mut()).enumerate() {
        let channel = slot % N;
        previous[channel] = byte.wrapping_add(previous[channel]);
        *target = previous[channel];
    }
}

/// PNG filter 4 over fixed-size pixels: each byte adds the Paeth prediction
/// from the pixel to its left, the row above, and the row above-left. The
/// chunked loop keeps the three neighbours in registers instead of indexing
/// `out[index - bpp]` and `previous[index]` per byte, which is most of the
/// predictor cost on a scanned RGB page.
fn paeth_pixels<const N: usize>(row: &[u8], previous: &[u8], out: &mut [u8]) {
    let (encoded, encoded_rest) = row.as_chunks::<N>();
    let (up, up_rest) = previous.as_chunks::<N>();
    let (decoded, decoded_rest) = out.as_chunks_mut::<N>();
    let mut left = [0_u8; N];
    let mut up_left = [0_u8; N];
    for ((source, above), target) in encoded.iter().zip(up.iter()).zip(decoded.iter_mut()) {
        for slot in 0..N {
            let up_byte = above[slot];
            let value = source[slot].wrapping_add(paeth(left[slot], up_byte, up_left[slot]));
            left[slot] = value;
            up_left[slot] = up_byte;
            target[slot] = value;
        }
    }
    for (slot, ((&byte, &above), target)) in encoded_rest
        .iter()
        .zip(up_rest)
        .zip(decoded_rest.iter_mut())
        .enumerate()
    {
        let channel = slot % N;
        let value = byte.wrapping_add(paeth(left[channel], above, up_left[channel]));
        left[channel] = value;
        up_left[channel] = above;
        *target = value;
    }
}

/// PNG filter 3 over fixed-size pixels: each byte adds the mean of its left
/// neighbour (same channel, previous pixel) and the byte above it.
fn average_pixels<const N: usize>(row: &[u8], previous: &[u8], out: &mut [u8]) {
    let (encoded, encoded_rest) = row.as_chunks::<N>();
    let (up, up_rest) = previous.as_chunks::<N>();
    let (decoded, decoded_rest) = out.as_chunks_mut::<N>();
    let mut left = [0_u8; N];
    for ((source, above), target) in encoded.iter().zip(up.iter()).zip(decoded.iter_mut()) {
        for slot in 0..N {
            left[slot] = source[slot]
                .wrapping_add(((u16::from(left[slot]) + u16::from(above[slot])) / 2) as u8);
            target[slot] = left[slot];
        }
    }
    for (slot, ((&byte, &above), target)) in encoded_rest
        .iter()
        .zip(up_rest)
        .zip(decoded_rest.iter_mut())
        .enumerate()
    {
        let channel = slot % N;
        left[channel] =
            byte.wrapping_add(((u16::from(left[channel]) + u16::from(above)) / 2) as u8);
        *target = left[channel];
    }
}

/// Decode a stream row by row without materialising the whole image.
///
/// A scanned page is decoded at its native resolution only to be averaged down
/// to the size it is drawn at, so the full raster — hundreds of megabytes for a
/// high-DPI scan — is built and then thrown away. This reconstructs one row at
/// a time and hands it to `visit`, so the caller accumulates straight into its
/// target grid and the full-size buffer is never allocated. That matters most
/// under wasm, where every byte moved is a `memory.copy`/`memory.fill` host
/// call rather than an inline `memcpy`.
///
/// Only a single `/FlateDecode` filter with a predictor is streamed; any other
/// chain decodes in full and visits the result as one row, which keeps the
/// caller correct without a second decode path. The byte budget applies to the
/// reconstructed output exactly as [`decode_filter_with_limit`] does.
pub fn decode_rows_with_limit(
    chain: &[FilterSpec],
    data: &[u8],
    limit: usize,
    plain_row_bytes: usize,
    mut visit: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    // Only the single-Flate case streams. Anything else (LZW, ASCII filters, a
    // chain, fax) decodes in full, then hands the caller the same row view the
    // streaming case does: a row-oriented caller (image downscaling) otherwise
    // treats the whole raster as one source row and leaves the rest black.
    let single_flate = matches!(chain, [spec] if spec.filter == Filter::FlateDecode);
    if !single_flate {
        let decoded = decode_chain_with_limit(data, chain, limit)?;
        if plain_row_bytes == 0 {
            return visit(&decoded);
        }
        for row in decoded.chunks(plain_row_bytes.max(1)) {
            visit(row)?;
        }
        return Ok(());
    }
    let spec = &chain[0];
    let predictor = Predictor::from_dict(spec.parms.as_ref())?;
    // Predictor 1 (none) has no row structure of its own: the `/Columns` a PNG
    // or TIFF predictor carries is absent, so the byte width of a row is the
    // caller's to state (`plain_row_bytes`, the image's width x components x
    // bytes-per-component). With it, the raw inflate is streamed in fixed rows
    // so the caller sees a uniform interface; without it there is nothing to
    // chunk on and the whole image is visited once.
    let row_bytes = predictor_row_bytes(&predictor)?;
    if row_bytes == 0 && plain_row_bytes == 0 {
        let decoded =
            decode_filter_with_limit(Filter::FlateDecode, data, spec.parms.as_ref(), limit)?;
        return visit(&decoded);
    }
    // Predictor 1 (none) streams fixed-size rows of the caller's width with no
    // tag and no reconstruction; a predictor row is `tag + row_bytes`, where the
    // tag is the PNG filter byte and TIFF has none.
    let encoded_row = if row_bytes == 0 {
        plain_row_bytes
    } else {
        predictor_tag_bytes(&predictor) + row_bytes
    };
    #[cfg(feature = "std")]
    {
        inflate_rows_fdeflate(data, limit, &predictor, row_bytes, encoded_row, visit)
    }
    #[cfg(not(feature = "std"))]
    {
        inflate_rows_miniz(data, limit, &predictor, row_bytes, encoded_row, visit)
    }
}

/// Turns decoded bytes into rows for [`decode_rows_with_limit`]'s caller: a
/// predictor-1 row is visited as it inflates, and a predictor row is
/// reconstructed against the previous one before it is visited.
struct RowDecoder<'a, F: FnMut(&[u8]) -> Result<()>> {
    predictor: &'a Predictor,
    row_bytes: usize,
    encoded_row: usize,
    previous: Vec<u8>,
    reconstructed: Vec<u8>,
    visit: F,
}

impl<'a, F: FnMut(&[u8]) -> Result<()>> RowDecoder<'a, F> {
    fn new(predictor: &'a Predictor, row_bytes: usize, encoded_row: usize, visit: F) -> Self {
        Self {
            predictor,
            row_bytes,
            encoded_row,
            previous: vec![0_u8; row_bytes],
            reconstructed: vec![0_u8; row_bytes],
            visit,
        }
    }

    /// Visit every complete encoded row in `window[start..end]` and return the
    /// index of the next row's start.
    fn drain(&mut self, window: &[u8], mut start: usize, end: usize) -> Result<usize> {
        while end - start >= self.encoded_row {
            let row = &window[start..start + self.encoded_row];
            if self.row_bytes == 0 {
                (self.visit)(row)?;
            } else {
                reconstruct_row(row, self.predictor, &self.previous, &mut self.reconstructed)?;
                (self.visit)(&self.reconstructed)?;
                // `previous` now holds this row for the next one's up/paeth, and
                // `reconstructed` is reused as the next output without a fresh
                // allocation.
                core::mem::swap(&mut self.previous, &mut self.reconstructed);
            }
            start += self.encoded_row;
        }
        Ok(start)
    }
}

/// Inflate a zlib stream row by row with `fdeflate`, the same fast decoder the
/// whole-stream path uses: on a scanned page's Flate data it is about twice
/// `miniz_oxide`'s speed, and its Adler-32 comes from a SIMD implementation
/// rather than the scalar one in `adler2`.
///
/// The decompressor's back references address the output buffer itself, so the
/// window keeps at least 32 KiB behind the write position; bytes are consumed
/// through `start` and dropped only together with the history that can no
/// longer be referenced.
#[cfg(feature = "std")]
fn inflate_rows_fdeflate(
    data: &[u8],
    limit: usize,
    predictor: &Predictor,
    row_bytes: usize,
    encoded_row: usize,
    visit: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    /// The furthest a deflate back reference can reach.
    const HISTORY: usize = 32 * 1024;
    /// Output per `Decompressor::read`; larger chunks amortise the history copy.
    const CHUNK: usize = 512 * 1024;
    let mut decoder = RowDecoder::new(predictor, row_bytes, encoded_row, visit);
    let mut window = vec![0_u8; encoded_row.max(HISTORY) + CHUNK];
    let mut filled = 0usize;
    let mut start = 0usize;
    let mut consumed = 0usize;
    let mut produced = 0usize;
    let mut decompressor = fdeflate::Decompressor::new();
    loop {
        // Drop the consumed prefix — keeping the last `HISTORY` bytes the
        // decompressor might still refer to, and never dropping unprocessed
        // bytes — once less than a chunk of room is left to write into.
        if window.len() - filled < CHUNK {
            let keep = start.min(filled.saturating_sub(HISTORY));
            window.copy_within(keep..filled, 0);
            filled -= keep;
            start -= keep;
        }
        let (read, written) = decompressor
            .read(&data[consumed..], &mut window, filled, true)
            .map_err(|_| Error::unexpected_eof("FlateDecode payload"))?;
        consumed += read;
        if written > 0 {
            filled += written;
            produced += written;
            if produced > limit {
                return Err(Error::Limit {
                    what: "a Flate stream",
                    limit,
                });
            }
            start = decoder.drain(&window, start, filled)?;
        }
        if decompressor.is_done() {
            break;
        }
        if read == 0 && written == 0 {
            return Err(Error::unexpected_eof("FlateDecode payload"));
        }
    }
    Ok(())
}

/// The `no_std` row decoder: `miniz_oxide`'s incremental inflate, since
/// `fdeflate` is not a `no_std` crate. Same row handling, same errors.
#[cfg(not(feature = "std"))]
fn inflate_rows_miniz(
    data: &[u8],
    limit: usize,
    predictor: &Predictor,
    row_bytes: usize,
    encoded_row: usize,
    visit: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let mut decoder = RowDecoder::new(predictor, row_bytes, encoded_row, visit);
    let mut state = InflateState::new(DataFormat::Zlib);
    // Decoded bytes are appended to `raw` and consumed from `start`, so a row is
    // visited where it sits instead of being moved out with `Vec::drain` every
    // line — a scanned page is tens of thousands of rows. The buffer is
    // compacted only once 64 KiB has been consumed (or nothing is left), which
    // amortises the copy over the bytes it moves.
    let mut raw: Vec<u8> = Vec::new();
    let mut start = 0usize;
    let mut consumed = 0usize;
    let mut produced = 0usize;
    loop {
        let flush = if consumed >= data.len() {
            MZFlush::Finish
        } else {
            MZFlush::None
        };
        let mut chunk = [0u8; 32 * 1024];
        let result = inflate(&mut state, &data[consumed..], &mut chunk, flush);
        consumed += result.bytes_consumed;
        if result.bytes_written > 0 {
            produced += result.bytes_written;
            if produced > limit {
                return Err(Error::Limit {
                    what: "a Flate stream",
                    limit,
                });
            }
            raw.extend_from_slice(&chunk[..result.bytes_written]);
            start = decoder.drain(&raw, start, raw.len())?;
            if start > 0 && (start >= 64 * 1024 || start >= raw.len()) {
                raw.copy_within(start.., 0);
                raw.truncate(raw.len() - start);
                start = 0;
            }
        }
        match result.status {
            Ok(MZStatus::StreamEnd) => break,
            Ok(MZStatus::Ok) => {
                if consumed >= data.len() && result.bytes_written == 0 {
                    return Err(Error::unexpected_eof("FlateDecode payload"));
                }
            }
            _ => return Err(Error::unexpected_eof("FlateDecode payload")),
        }
    }
    Ok(())
}

/// The bytes one predictor consumes per row beyond the row itself: a PNG row
/// is prefixed by its filter byte, a TIFF row by nothing.
fn predictor_tag_bytes(predictor: &Predictor) -> usize {
    match predictor.predictor {
        10..=15 => 1,
        _ => 0,
    }
}

/// The reconstructed size of one row, or `0` when the predictor does not
/// define rows (predictor 1).
fn predictor_row_bytes(predictor: &Predictor) -> Result<usize> {
    let colors = usize::from(predictor.colors.max(1));
    let bits = usize::from(predictor.bits_per_component.max(1));
    let columns = usize::from(predictor.columns.max(1));
    match predictor.predictor {
        1 => Ok(0),
        2 => tiff::row_bytes(columns, colors, predictor.bits_per_component),
        10..=15 => Ok((columns * colors * bits).div_ceil(8)),
        _ => Err(Error::Malformed {
            what: "unsupported /Predictor",
            offset: None,
        }),
    }
}

/// Reconstruct one encoded row into `out`, reading `previous` for the up and
/// paeth predictors. This mirrors [`png_predictor`]/[`tiff_predictor`] per row
/// so the streaming and whole-image paths agree byte for byte.
fn reconstruct_row(
    row: &[u8],
    predictor: &Predictor,
    previous: &[u8],
    out: &mut [u8],
) -> Result<()> {
    match predictor.predictor {
        1 => out.copy_from_slice(row),
        2 => {
            out.copy_from_slice(row);
            let colors = usize::from(predictor.colors.max(1));
            let columns = usize::from(predictor.columns.max(1));
            tiff::difference_row(out, columns, colors, predictor.bits_per_component)?;
        }
        10..=15 => {
            // The filter byte prefixes the encoded row.
            let filter = row[0];
            let colors = usize::from(predictor.colors.max(1));
            let bits = usize::from(predictor.bits_per_component.max(1));
            let bpp = (colors * bits).div_ceil(8);
            reconstruct_png_row(filter, &row[1..], previous, bpp, out)?;
        }
        _ => {
            return Err(Error::Malformed {
                what: "unsupported /Predictor",
                offset: None,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_DECODE_LIMIT, Filter, FilterSpec, MAX_FILTER_CHAIN, Predictor, apply_predictor,
        ascii_hex_decode, ascii85_decode, decode_chain, decode_rows_with_limit, fax_decode,
        lzw_decode, run_length_decode,
    };
    use crate::error::Error;
    use crate::object::{Dictionary, Object};

    fn parms(entries: &[(&str, Object)]) -> Dictionary {
        let mut dict = Dictionary::new();
        for (name, value) in entries {
            dict.insert(name.as_bytes(), value.clone());
        }
        dict
    }

    #[test]
    fn filter_names_map_to_filters() {
        assert_eq!(
            Filter::from_name(b"FlateDecode").expect("flate"),
            Filter::FlateDecode
        );
        assert_eq!(
            Filter::from_name(b"Fl").expect("flate"),
            Filter::FlateDecode
        );
        assert_eq!(
            Filter::from_name(b"LZWDecode").expect("lzw"),
            Filter::LzwDecode
        );
        assert_eq!(
            Filter::from_name(b"ASCIIHexDecode").expect("ahx"),
            Filter::AsciiHexDecode
        );
        assert_eq!(
            Filter::from_name(b"ASCII85Decode").expect("a85"),
            Filter::Ascii85Decode
        );
        assert_eq!(
            Filter::from_name(b"RunLengthDecode").expect("rl"),
            Filter::RunLengthDecode
        );
        assert_eq!(Filter::FlateDecode.name(), "FlateDecode");
        let image = Filter::from_name(b"DCTDecode").expect_err("image filter");
        assert!(image.to_string().contains("out of scope"), "{image}");
        assert!(Filter::from_name(b"Nope").is_err());
    }

    #[test]
    fn ascii_hex_decodes_with_and_without_the_terminator() {
        assert_eq!(ascii_hex_decode(b"48656C6C6F>").expect("hex"), b"Hello");
        assert_eq!(ascii_hex_decode(b"48 65 6c 6C 6f").expect("hex"), b"Hello");
        assert_eq!(
            ascii_hex_decode(b"414").expect("odd digit"),
            vec![0x41, 0x40]
        );
        assert_eq!(ascii_hex_decode(b">").expect("empty"), Vec::<u8>::new());
        assert!(ascii_hex_decode(b"48G").is_err());
    }

    #[test]
    fn ascii85_decodes_groups_shortcuts_and_partials() {
        // "Hello" as ASCII85 is "87cURDZ".
        assert_eq!(ascii85_decode(b"87cURDZ~>").expect("ascii85"), b"Hello");
        assert_eq!(ascii85_decode(b"87cURDZ").expect("no terminator"), b"Hello");
        assert_eq!(ascii85_decode(b"@:E^").expect("three bytes"), b"abc");
        assert_eq!(ascii85_decode(b"z~>").expect("z shortcut"), [0, 0, 0, 0]);
        assert_eq!(ascii85_decode(b"<~87cURDZ~>").expect("prefix"), b"Hello");
        assert_eq!(ascii85_decode(b"").expect("empty"), Vec::<u8>::new());
        assert!(ascii85_decode(b"87{UR").is_err(), "character out of range");
        assert_eq!(ascii85_decode(b"87").expect("partial").len(), 1);
        assert!(ascii85_decode(b"8").is_err(), "single trailing character");
        assert!(ascii85_decode(b"zZ~>").is_err(), "z inside a group");
    }

    #[test]
    fn run_length_decodes_literal_and_repeat_runs() {
        let limit = DEFAULT_DECODE_LIMIT;
        // 2 literal bytes "AB", then 3 copies of 'x' (257-254=3), then EOD.
        let sample = [1, b'A', b'B', 254, b'x', 128];
        let decoded = run_length_decode(&sample, limit).expect("runlength");
        assert_eq!(decoded, b"ABxxx");
        assert_eq!(run_length_decode(&[128], limit).expect("empty"), b"");
        assert!(run_length_decode(&[5, b'A'], limit).is_err());
        assert!(run_length_decode(&[254], limit).is_err());
    }

    #[test]
    fn lzw_decodes_a_hand_computed_vector() {
        // 9-bit MSB-first codes 65 ('A'), 66 ('B'), 67 ('C'), 257 (EOD).
        let data = [0x20, 0x90, 0x88, 0x70, 0x10];
        assert_eq!(
            lzw_decode(&data, true, DEFAULT_DECODE_LIMIT).expect("lzw"),
            b"ABC"
        );
        assert_eq!(
            lzw_decode(&data, false, DEFAULT_DECODE_LIMIT).expect("lzw"),
            b"ABC"
        );
    }

    #[test]
    fn lzw_handles_clear_codes_and_growing_code_widths() {
        // Produced by an independent encoder: clear code, 9-bit codes, width
        // growth at the EarlyChange boundaries, end-of-data. Decoding 360 bytes
        // of text exercises the 9 -> 10 bit step.
        let text: Vec<u8> = b"The quick brown fox jumps over the lazy dog. ".repeat(8);
        let encoded = bytes(concat!(
            "80150d065101c4ea69319ac4062391bcee6e10198de78101a8ea6d381cc406f3",
            "b194e4203a40c406c309e8f220321bcce2e1040a09068442a190e8844a29168c",
            "46a391e9048a4926944aa592e82c1e130b86c3e23138ac5e331b8ec7e43049fc",
            "9e532b96c8a614799d2a6d4d9cd42795391c96ad42accbe8d32a4cd69938a7ce",
            "ea53eb3506b144addb2694b9bd3a75519ed52eb57a1d6ad748bdd7ee17fb1dd2",
            "8184b4d166388af5befd62b9e0b1f68808"
        ));
        assert_eq!(
            lzw_decode(&encoded, true, DEFAULT_DECODE_LIMIT).expect("lzw"),
            text
        );
    }

    fn bytes(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .chunks(2)
            .map(|pair| {
                u8::from_str_radix(core::str::from_utf8(pair).expect("hex"), 16).expect("hex")
            })
            .collect()
    }

    #[test]
    fn png_predictors_undo_every_row_filter() {
        // Two rows of three bytes with explicit PNG filter bytes.
        let none = [0, 1, 2, 3, 0, 4, 5, 6];
        let sub = [1, 1, 1, 1, 1, 4, 1, 1];
        let up = [2, 1, 2, 3, 2, 3, 3, 3];
        let average = [3, 1, 2, 2, 3, 4, 2, 2];
        let paeth = [4, 1, 1, 1, 4, 3, 1, 1];
        let settings = Predictor {
            predictor: 15,
            colors: 1,
            bits_per_component: 8,
            columns: 3,
        };
        for encoded in [none, sub, up, average, paeth] {
            assert_eq!(
                apply_predictor(&encoded, settings).expect("predictor"),
                vec![1, 2, 3, 4, 5, 6],
                "encoded {encoded:?}"
            );
        }
        assert!(
            apply_predictor(&[9, 1, 2, 3], settings).is_err(),
            "bad filter byte"
        );
    }

    #[test]
    fn png_predictor_handles_a_wide_pixel_and_many_rows() {
        // A 3-component 8-bit pixel makes `bpp` 3; with two columns the row is
        // six bytes, so the Sub and Paeth head (the first `bpp` bytes, which have
        // no predecessor) exercise the `bpp <= row_bytes` path. Three rows also
        // check that the two alternating buffers carry `previous` correctly.
        let settings = Predictor {
            predictor: 15,
            colors: 3,
            bits_per_component: 8,
            columns: 2,
        };
        // Row 0 (None): six raw bytes pass through. Row 1 (Sub, bpp 3): the first
        // three bytes pass through, each later byte adds the one three places
        // before it. Row 2 (Paeth) with zero deltas: the predictor of (0, up, 0)
        // is `up`, so the row equals row 1.
        let encoded = [
            0, 1, 2, 3, 4, 5, 6, // row 0, filter None
            1, 10, 10, 10, 7, 7, 7, // row 1, filter Sub
            4, 0, 0, 0, 0, 0, 0, // row 2, filter Paeth, zero deltas
        ];
        assert_eq!(
            apply_predictor(&encoded, settings).expect("predictor"),
            vec![
                1, 2, 3, 4, 5, 6, // row 0: None passes through
                10, 10, 10, 17, 17, 17, // row 1: head 10,10,10 then 7+previous
                10, 10, 10, 17, 17, 17, // row 2: paeth(0,up,0)=up=row 1
            ]
        );
    }

    #[test]
    fn png_predictor_sub_with_a_wide_pixel_head() {
        // `bpp` (6) equals the row (6) for a single 3-component 16-bit column:
        // the Sub head is the whole row, the differencing loop never runs, and
        // every byte passes through.
        let settings = Predictor {
            predictor: 15,
            colors: 3,
            bits_per_component: 16,
            columns: 1,
        };
        // One row, filter Sub, six bytes: no predecessor within the row.
        let encoded = [1, 7, 8, 9, 10, 11, 12];
        assert_eq!(
            apply_predictor(&encoded, settings).expect("predictor"),
            vec![7, 8, 9, 10, 11, 12]
        );
    }

    #[test]
    fn tiff_predictor_is_horizontal_differencing() {
        let encoded = [10, 10, 10, 1, 0, 0];
        let settings = Predictor {
            predictor: 2,
            colors: 1,
            bits_per_component: 8,
            columns: 3,
        };
        assert_eq!(
            apply_predictor(&encoded, settings).expect("tiff"),
            vec![10, 20, 30, 1, 1, 1]
        );
        let rgb = Predictor {
            predictor: 2,
            colors: 3,
            bits_per_component: 8,
            columns: 2,
        };
        assert_eq!(
            apply_predictor(&[1, 2, 3, 10, 10, 10], rgb).expect("tiff rgb"),
            vec![1, 2, 3, 11, 12, 13]
        );
        let unsupported = Predictor {
            predictor: 2,
            bits_per_component: 3,
            ..Predictor::default()
        };
        assert!(apply_predictor(&[0, 0], unsupported).is_err());
        assert!(
            apply_predictor(
                &[0],
                Predictor {
                    predictor: 7,
                    ..Predictor::default()
                }
            )
            .is_err()
        );
    }

    /// The TIFF predictor's one-component path works eight bytes at a time;
    /// rows longer than that, and rows that end part-way through a block, must
    /// still be the running sum the definition asks for, for every component
    /// count.
    #[test]
    fn tiff_predictor_long_rows_wrap_like_the_definition() {
        let mut seed = 0x1234_5678_u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        for (colors, columns) in [(1_usize, 37_usize), (3, 11), (4, 9)] {
            let row_bytes = colors * columns;
            let data: Vec<u8> = (0..row_bytes * 3).map(|_| next()).collect();
            let settings = Predictor {
                predictor: 2,
                colors: u8::try_from(colors).expect("colors"),
                bits_per_component: 8,
                columns: u16::try_from(columns).expect("columns"),
            };
            let mut expected = data.clone();
            for row in expected.chunks_mut(row_bytes) {
                for index in colors..row.len() {
                    row[index] = row[index].wrapping_add(row[index - colors]);
                }
            }
            assert_eq!(
                apply_predictor(&data, settings).expect("tiff"),
                expected,
                "{colors} components, {row_bytes}-byte rows"
            );
        }
    }

    /// The PNG predictors' per-pixel chunk loops must agree with the per-byte
    /// definition on rows longer than a few bytes, over every filter type.
    #[test]
    fn png_predictor_long_rows_match_the_definition() {
        let colors = 3_usize;
        let columns = 17_usize;
        let bpp = 3_usize;
        let row_bytes = colors * columns;
        let filters = [0_u8, 1, 2, 3, 4, 1, 3, 2, 4, 0, 4, 1];
        let mut seed = 0x9E37_79B9_u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        let mut encoded = Vec::new();
        for &filter in &filters {
            encoded.push(filter);
            encoded.extend((0..row_bytes).map(|_| next()));
        }
        let mut expected = Vec::new();
        let mut previous = vec![0_u8; row_bytes];
        for (index, &filter) in filters.iter().enumerate() {
            let row = &encoded[index * (row_bytes + 1) + 1..(index + 1) * (row_bytes + 1)];
            let mut current = vec![0_u8; row_bytes];
            match filter {
                0 => current.copy_from_slice(row),
                1 => {
                    current[..bpp].copy_from_slice(&row[..bpp]);
                    for i in bpp..row_bytes {
                        current[i] = row[i].wrapping_add(current[i - bpp]);
                    }
                }
                2 => {
                    for i in 0..row_bytes {
                        current[i] = row[i].wrapping_add(previous[i]);
                    }
                }
                3 => {
                    for i in 0..bpp {
                        current[i] = row[i].wrapping_add(previous[i] / 2);
                    }
                    for i in bpp..row_bytes {
                        let left = current[i - bpp];
                        let up = previous[i];
                        current[i] =
                            row[i].wrapping_add(((u16::from(left) + u16::from(up)) / 2) as u8);
                    }
                }
                4 => {
                    for i in 0..bpp {
                        current[i] = row[i].wrapping_add(super::paeth(0, previous[i], 0));
                    }
                    for i in bpp..row_bytes {
                        current[i] = row[i].wrapping_add(super::paeth(
                            current[i - bpp],
                            previous[i],
                            previous[i - bpp],
                        ));
                    }
                }
                _ => unreachable!(),
            }
            expected.extend_from_slice(&current);
            previous = current;
        }
        let settings = Predictor {
            predictor: 15,
            colors: 3,
            bits_per_component: 8,
            columns: 17,
        };
        assert_eq!(apply_predictor(&encoded, settings).expect("png"), expected);
    }

    #[test]
    fn decoders_report_bad_payloads() {
        assert!(matches!(
            super::decode_filter(Filter::FlateDecode, b"not deflate at all", None),
            Err(Error::Malformed { .. })
        ));
        assert!(matches!(
            super::decode_filter(Filter::Ascii85Decode, b"87{UR", None),
            Err(Error::UnexpectedByte { .. })
        ));
    }

    #[test]
    fn filter_specs_read_names_arrays_and_parms() {
        let dict = parms(&[("Filter", Object::name("FlateDecode"))]);
        let specs = FilterSpec::from_dict(&dict).expect("single filter");
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].filter, Filter::FlateDecode);
        assert!(specs[0].parms.is_none());

        let dict = parms(&[
            (
                "Filter",
                Object::array([Object::name("ASCII85Decode"), Object::name("FlateDecode")]),
            ),
            (
                "DecodeParms",
                Object::array([
                    Object::Null,
                    Object::Dictionary(parms(&[("Predictor", Object::Integer(12))])),
                ]),
            ),
        ]);
        let specs = FilterSpec::from_dict(&dict).expect("filter array");
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].filter, Filter::Ascii85Decode);
        assert!(specs[0].parms.is_none());
        assert_eq!(specs[1].filter, Filter::FlateDecode);
        assert!(specs[1].parms.is_some());

        let indirect = parms(&[("Filter", Object::reference(crate::ObjectId::new(9, 0)))]);
        assert!(FilterSpec::from_dict(&indirect).is_err());
        let bad_entry = parms(&[("Filter", Object::array([Object::Integer(1)]))]);
        assert!(FilterSpec::from_dict(&bad_entry).is_err());
    }

    #[test]
    fn filter_chains_are_capped_at_64_filters() {
        let filters = Object::Array(
            (0..=MAX_FILTER_CHAIN)
                .map(|_| Object::name("FlateDecode"))
                .collect(),
        );
        let dict = parms(&[("Filter", filters)]);
        assert!(matches!(
            FilterSpec::from_dict(&dict),
            Err(Error::TooMany {
                what: "/Filter entries",
                limit: MAX_FILTER_CHAIN
            })
        ));

        let parms_array = Object::Array(vec![Object::Null; MAX_FILTER_CHAIN + 1]);
        let dict = parms(&[
            ("Filter", Object::name("FlateDecode")),
            ("DecodeParms", parms_array),
        ]);
        assert!(matches!(
            FilterSpec::from_dict(&dict),
            Err(Error::TooMany {
                what: "/DecodeParms entries",
                limit: MAX_FILTER_CHAIN
            })
        ));

        let chain = vec![
            FilterSpec {
                filter: Filter::RunLengthDecode,
                parms: None,
            };
            MAX_FILTER_CHAIN + 1
        ];
        assert!(matches!(
            decode_chain(&[], &chain),
            Err(Error::TooMany {
                what: "filter chain",
                limit: MAX_FILTER_CHAIN
            })
        ));
    }

    #[test]
    fn chains_apply_in_order() {
        // "Hello" -> ASCII85 -> and back again through a one-filter chain.
        let encoded = b"87cURDZ~>";
        let chain = [FilterSpec {
            filter: Filter::Ascii85Decode,
            parms: None,
        }];
        assert_eq!(decode_chain(encoded, &chain).expect("chain"), b"Hello");
        assert_eq!(decode_chain(b"Hello", &[]).expect("empty chain"), b"Hello");
    }

    #[test]
    fn predictor_defaults_are_inert() {
        assert_eq!(
            Predictor::from_dict(None).expect("defaults"),
            Predictor::default()
        );
        assert_eq!(
            apply_predictor(b"abc", Predictor::default()).expect("none"),
            b"abc"
        );
    }

    /// The streaming row decode must reconstruct exactly the bytes the whole
    /// image decode produces, for both predictor families, so a caller that
    /// streams a downsample sees the same samples as one that decodes in full.
    #[test]
    fn streamed_rows_match_the_whole_image_decode() {
        use miniz_oxide::deflate::compress_to_vec_zlib;

        // A 3-component 8-bit image, three rows, each row a different PNG filter
        // (None, Sub, Paeth) so the up/paeth `previous` chaining is exercised.
        let settings = Predictor {
            predictor: 15,
            colors: 3,
            bits_per_component: 8,
            columns: 2,
        };
        let encoded = [
            0u8, 1, 2, 3, 4, 5, 6, // row 0, None
            1, 10, 10, 10, 7, 7, 7, // row 1, Sub
            4, 0, 0, 0, 0, 0, 0, // row 2, Paeth
        ];
        let expected = apply_predictor(&encoded, settings).expect("whole");
        let compressed = compress_to_vec_zlib(&encoded, 6);
        let chain = [FilterSpec {
            filter: Filter::FlateDecode,
            parms: Some(parms(&[
                ("Predictor", Object::Integer(15)),
                ("Colors", Object::Integer(3)),
                ("BitsPerComponent", Object::Integer(8)),
                ("Columns", Object::Integer(2)),
            ])),
        }];
        let mut streamed = Vec::new();
        decode_rows_with_limit(&chain, &compressed, 1 << 20, 0, |row| {
            streamed.extend_from_slice(row);
            Ok(())
        })
        .expect("stream");
        assert_eq!(streamed, expected);

        // The TIFF predictor (2) has no filter byte; same equivalence check.
        let tiff = Predictor {
            predictor: 2,
            colors: 3,
            bits_per_component: 8,
            columns: 2,
        };
        let tiff_encoded = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let tiff_expected = apply_predictor(&tiff_encoded, tiff).expect("tiff whole");
        let tiff_compressed = compress_to_vec_zlib(&tiff_encoded, 6);
        let tiff_chain = [FilterSpec {
            filter: Filter::FlateDecode,
            parms: Some(parms(&[
                ("Predictor", Object::Integer(2)),
                ("Colors", Object::Integer(3)),
                ("BitsPerComponent", Object::Integer(8)),
                ("Columns", Object::Integer(2)),
            ])),
        }];
        let mut tiff_streamed = Vec::new();
        decode_rows_with_limit(&tiff_chain, &tiff_compressed, 1 << 20, 0, |row| {
            tiff_streamed.extend_from_slice(row);
            Ok(())
        })
        .expect("tiff stream");
        assert_eq!(tiff_streamed, tiff_expected);
    }

    /// `/Predictor 1` (none) defines no rows of its own, so the caller states
    /// the row width and the raw inflate is streamed in fixed rows. The OCP
    /// cover logo is exactly this: a plain Flate RGB image with an `/SMask`,
    /// which without row streaming decoded as one whole-image "row" and so
    /// downsampled to a blank page.
    #[test]
    fn a_predictor_none_image_streams_in_the_callers_rows() {
        use miniz_oxide::deflate::compress_to_vec_zlib;
        // 4 wide x 3 tall, 1 component: rows are [1,2,3,4] [5,6,7,8] [9,10,11,12].
        let plain = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let compressed = compress_to_vec_zlib(&plain, 6);
        let chain = [FilterSpec {
            filter: Filter::FlateDecode,
            parms: None,
        }];
        let mut rows: Vec<Vec<u8>> = Vec::new();
        decode_rows_with_limit(&chain, &compressed, 1 << 20, 4, |row| {
            rows.push(row.to_vec());
            Ok(())
        })
        .expect("stream");
        assert_eq!(
            rows,
            vec![vec![1u8, 2, 3, 4], vec![5, 6, 7, 8], vec![9, 10, 11, 12],]
        );

        // Without a stated row width there is nothing to chunk on, so the whole
        // image is visited once -- the behaviour a caller that decodes in full
        // relies on.
        let mut whole: Vec<Vec<u8>> = Vec::new();
        decode_rows_with_limit(&chain, &compressed, 1 << 20, 0, |row| {
            whole.push(row.to_vec());
            Ok(())
        })
        .expect("whole");
        assert_eq!(whole, vec![plain.to_vec()]);
    }

    /// A chain that is not a single Flate filter is decoded in full and visited
    /// once, so the streaming entry point is correct for every filter shape.
    #[test]
    fn a_non_flate_chain_is_visited_whole() {
        let data = b"48656c6c6f>"; // ASCIIHex of "Hello"
        let chain = [FilterSpec {
            filter: Filter::AsciiHexDecode,
            parms: None,
        }];
        let mut rows = Vec::new();
        decode_rows_with_limit(&chain, data, 1 << 20, 0, |row| {
            rows.push(row.to_vec());
            Ok(())
        })
        .expect("hex");
        assert_eq!(rows, vec![b"Hello".to_vec()]);
    }

    /// A fax `/Columns` in the billions would size `fax::decode`'s per-line
    /// buffers for gigabytes before any output is checked; the bound refuses it.
    #[test]
    fn an_implausible_fax_columns_is_refused() {
        let parms = parms(&[
            ("Columns", Object::Integer(4_000_000_000)),
            ("K", Object::Integer(-1)),
        ]);
        let started = std::time::Instant::now();
        let error = fax_decode(&[0xFF; 64], Some(&parms), DEFAULT_DECODE_LIMIT)
            .expect_err("implausible /Columns is refused");
        assert!(error.to_string().contains("implausibly large"), "{error}");
        assert!(
            started.elapsed().as_secs_f64() < 1.0,
            "refused before allocating: {:?}",
            started.elapsed()
        );
    }

    /// A PNG predictor row wider than any real image is refused before its two
    /// row buffers are allocated.
    #[test]
    fn an_implausible_predictor_row_is_refused() {
        let parms = parms(&[
            ("Predictor", Object::Integer(15)),
            ("Columns", Object::Integer(65_535)),
            ("Colors", Object::Integer(255)),
            ("BitsPerComponent", Object::Integer(255)),
        ]);
        let error =
            Predictor::from_dict(Some(&parms)).expect_err("implausible predictor row is refused");
        assert!(
            error.to_string().contains("wider than any real image"),
            "{error}"
        );
    }

    /// A real predictor row (a scanned page) is still accepted.
    #[test]
    fn a_real_predictor_row_is_accepted() {
        let parms = parms(&[
            ("Predictor", Object::Integer(15)),
            ("Columns", Object::Integer(1728)),
            ("Colors", Object::Integer(1)),
            ("BitsPerComponent", Object::Integer(8)),
        ]);
        Predictor::from_dict(Some(&parms)).expect("a 1728-column row is fine");
    }
}
