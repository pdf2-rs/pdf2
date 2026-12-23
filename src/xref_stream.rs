//! Cross-reference streams (§7.5.8): `/Type /XRef` entry rows and their bounds.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::{DEFAULT_OBJECT_LIMIT, XrefEntry};
use crate::error::{Error, Result};
use crate::filter::{self, FilterSpec};
use crate::object::{Dictionary, Object};
use crate::parser::Parser;

/// How many entries one cross-reference stream may declare, matching the
/// default object ceiling: an entry costs a tree node, and a compressed stream
/// that expands to the decode budget must not turn into a map many times that
/// size before any object is even fetched.
const MAX_XREF_ENTRIES: usize = DEFAULT_OBJECT_LIMIT;

/// Read a `/Type /XRef` cross-reference stream at `offset` (§7.5.8).
pub(crate) fn parse_xref_stream(
    data: &[u8],
    offset: usize,
) -> Result<(BTreeMap<u32, XrefEntry>, Dictionary)> {
    let slice = data.get(offset..).ok_or(Error::Malformed {
        what: "cross-reference stream offset is past the end of the file",
        offset: Some(offset),
    })?;
    let mut parser = Parser::new(slice);
    let stream = match parser.parse_indirect_object()?.object {
        Object::Stream(stream) => stream,
        _ => {
            return Err(Error::Malformed {
                what: "startxref points at an object that is not a cross-reference stream",
                offset: Some(offset),
            });
        }
    };
    let dict = stream.dict().clone();
    if dict.get(b"Type") != Some(&Object::name("XRef")) {
        return Err(Error::Malformed {
            what: "cross-reference stream without /Type /XRef",
            offset: Some(offset),
        });
    }
    let widths = xref_widths(&dict)?;
    let row_bytes: usize = widths.iter().map(|width| usize::from(*width)).sum();
    if row_bytes == 0 {
        return Err(Error::Malformed {
            what: "/W of a cross-reference stream must not be all zero",
            offset: Some(offset),
        });
    }
    let index = xref_index(&dict)?;
    // Check the declared entry total before decoding the stream: a tiny
    // compressed stream can expand to the decode budget, and every row would
    // become a BTreeMap entry whose memory dwarfs the stream.
    let entries_count = index
        .iter()
        .try_fold(0_usize, |total, (_, count)| {
            usize::try_from(*count)
                .ok()
                .and_then(|count| total.checked_add(count))
                .filter(|total| *total <= MAX_XREF_ENTRIES)
        })
        .ok_or(Error::TooMany {
            what: "cross-reference stream entries",
            limit: MAX_XREF_ENTRIES,
        })?;
    // Rows beyond what `/Index` declares are never read, so do not let a tiny
    // Flate payload expand to the whole default decode budget (256 MiB) on
    // `Document::open` before the first row is examined. Compressed input can
    // legitimately be a little larger than its decoded rows, so the payload's
    // own length is allowed too; the whole-stream budget still caps the result.
    let declared_bytes = entries_count.checked_mul(row_bytes).ok_or(Error::TooMany {
        what: "cross-reference stream entries",
        limit: MAX_XREF_ENTRIES,
    })?;
    let decode_limit = declared_bytes
        .max(stream.data().len())
        .min(filter::DEFAULT_DECODE_LIMIT);
    let chain = FilterSpec::from_dict(&dict)?;
    let decoded = filter::decode_chain_with_limit(stream.data(), &chain, decode_limit)?;
    // Collect rows in reading order and build the map in one bulk pass, the
    // same way the classic table does: per-row `BTreeMap::entry` searches and
    // node splits otherwise dominate a large cross-reference stream.
    let mut entries = crate::xref_table::XrefBuilder::new();
    entries.reserve(entries_count);
    let mut position = 0;
    for (first, count) in index {
        if usize::try_from(count).map_or(true, |count| count > decoded.len()) {
            return Err(Error::Malformed {
                what: "cross-reference stream /Index count is implausible",
                offset: Some(offset),
            });
        }
        for index in 0..count {
            let row = decoded
                .get(position..position + row_bytes)
                .ok_or(Error::unexpected_eof("cross-reference stream entry"))?;
            position += row_bytes;
            let mut cursor = 0;
            let kind = read_xref_field(row, &mut cursor, widths[0], 1)?;
            let field_two = read_xref_field(row, &mut cursor, widths[1], 0)?;
            let field_three = read_xref_field(row, &mut cursor, widths[2], 0)?;
            let number = first.checked_add(index).ok_or(Error::Malformed {
                what: "cross-reference stream object number overflows",
                offset: Some(offset),
            })?;
            let entry = match kind {
                0 => XrefEntry::Free {
                    generation: u16::try_from(field_three).unwrap_or(u16::MAX),
                },
                1 => XrefEntry::InUse {
                    offset: usize::try_from(field_two).map_err(|_| Error::Malformed {
                        what: "cross-reference stream offset is out of range",
                        offset: Some(offset),
                    })?,
                    generation: u16::try_from(field_three).unwrap_or(u16::MAX),
                },
                2 => XrefEntry::Compressed {
                    stream: u32::try_from(field_two).map_err(|_| Error::Malformed {
                        what: "object stream number is out of range",
                        offset: Some(offset),
                    })?,
                    index: u32::try_from(field_three).map_err(|_| Error::Malformed {
                        what: "object stream index is out of range",
                        offset: Some(offset),
                    })?,
                },
                other => {
                    return Err(Error::Malformed {
                        what: match other {
                            3.. => "unknown cross-reference stream entry type",
                            _ => "cross-reference stream entry type",
                        },
                        offset: Some(offset),
                    });
                }
            };
            entries.insert(number, entry);
        }
    }
    Ok((entries.finish(), dict))
}

/// The three field widths from `/W`.
pub(crate) fn xref_widths(dict: &Dictionary) -> Result<[u8; 3]> {
    let Some(Object::Array(items)) = dict.get(b"W") else {
        return Err(Error::Malformed {
            what: "cross-reference stream needs a /W array",
            offset: None,
        });
    };
    if items.len() != 3 {
        return Err(Error::Malformed {
            what: "/W must hold exactly three integers",
            offset: None,
        });
    }
    let mut widths = [0_u8; 3];
    for (slot, item) in widths.iter_mut().zip(items) {
        let width = item
            .as_integer()
            .and_then(|value| u8::try_from(value).ok())
            .filter(|width| *width <= 8)
            .ok_or(Error::Malformed {
                what: "/W entries must be integers from 0 to 8",
                offset: None,
            })?;
        *slot = width;
    }
    Ok(widths)
}

/// The `(first, count)` subsections from `/Index`, defaulting to `0 … /Size`.
pub(crate) fn xref_index(dict: &Dictionary) -> Result<Vec<(u32, u32)>> {
    let Some(index) = dict.get(b"Index") else {
        let size = dict
            .get(b"Size")
            .and_then(Object::as_integer)
            .and_then(|size| u32::try_from(size).ok())
            .ok_or(Error::Malformed {
                what: "cross-reference stream needs a positive /Size",
                offset: None,
            })?;
        return Ok(vec![(0, size)]);
    };
    let Object::Array(items) = index else {
        return Err(Error::Malformed {
            what: "/Index must be an array of integer pairs",
            offset: None,
        });
    };
    if items.len() % 2 != 0 {
        return Err(Error::Malformed {
            what: "/Index must hold an even number of integers",
            offset: None,
        });
    }
    let mut subsections = Vec::with_capacity(items.len() / 2);
    for pair in items.chunks(2) {
        let first = pair[0].as_integer().and_then(|v| u32::try_from(v).ok());
        let count = pair[1].as_integer().and_then(|v| u32::try_from(v).ok());
        match (first, count) {
            (Some(first), Some(count)) => subsections.push((first, count)),
            _ => {
                return Err(Error::Malformed {
                    what: "/Index pairs must be non-negative integers",
                    offset: None,
                });
            }
        }
    }
    Ok(subsections)
}

/// One big-endian field of a cross-reference stream entry.
pub(crate) fn read_xref_field(
    row: &[u8],
    cursor: &mut usize,
    width: u8,
    default: u64,
) -> Result<u64> {
    let width = usize::from(width);
    if width == 0 {
        return Ok(default);
    }
    let field = row.get(*cursor..*cursor + width).ok_or(Error::Malformed {
        what: "cross-reference stream entry is shorter than /W says",
        offset: None,
    })?;
    *cursor += width;
    Ok(field
        .iter()
        .fold(0_u64, |value, byte| (value << 8) | u64::from(*byte)))
}
