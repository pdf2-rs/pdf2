//! Code-space and code → CID data appended to the generated predefined CMaps.
//!
//! The original `P2CV`/`P2VR` payload remains the extraction table. A footer
//! locates the rendering appendix; its leading five continuation bytes are an
//! invalid varint, so the original text decoder stops before the appendix.

use alloc::vec::Vec;

use super::{Predefined, PredefinedTable};

#[derive(Debug, Clone, Copy)]
struct CodeSpace {
    length: u8,
    low: u32,
    high: u32,
}

#[derive(Debug, Clone, Copy)]
struct CidRange {
    length: u8,
    low: u32,
    high: u32,
    first_cid: u32,
}

/// The rendering half of a generated predefined CMap.
#[derive(Debug, Clone, Default)]
pub(crate) struct Cids {
    spaces: Vec<CodeSpace>,
    mappings: Vec<CidRange>,
    lengths: alloc::boxed::Box<[u8]>,
    vertical_start: usize,
}

impl Cids {
    pub(crate) fn new(data: &[u8]) -> Self {
        payload(data).and_then(parse).unwrap_or_default()
    }

    fn cid(&self, code: u32, length: u8) -> Option<u32> {
        Self::lookup(&self.mappings[..self.vertical_start], code, length)
    }

    fn vertical_cid(&self, code: u32, length: u8) -> Option<u32> {
        Self::lookup(&self.mappings[self.vertical_start..], code, length)
    }

    fn lookup(mappings: &[CidRange], code: u32, length: u8) -> Option<u32> {
        let index = mappings.partition_point(|range| {
            range.length < length || (range.length == length && range.low <= code)
        });
        let range = index.checked_sub(1).map(|at| &mappings[at])?;
        (range.length == length && range.low <= code && code <= range.high)
            .then(|| range.first_cid + (code - range.low))
    }

    fn code_at(&self, bytes: &[u8], position: usize) -> Option<(u32, u8, usize)> {
        for &length in self.lengths.iter().rev() {
            let end = position.checked_add(usize::from(length))?;
            if end > bytes.len() {
                continue;
            }
            let code = bytes[position..end]
                .iter()
                .fold(0_u32, |value, byte| (value << 8) | u32::from(*byte));
            if self
                .spaces
                .iter()
                .any(|range| range.length == length && range.low <= code && code <= range.high)
            {
                return Some((code, length, end));
            }
        }
        None
    }
}

impl Predefined {
    /// Build a generated inverse CID → Unicode table for Type0 recovery.
    pub(crate) fn from_generated(data: &'static [u8]) -> Self {
        Self {
            table: PredefinedTable::new(data),
            cids: Cids::new(data),
            lengths: &data[4..6],
            vertical: false,
        }
    }

    /// The text a CID stands for, independent of a character-code width.
    pub(crate) fn code_text(&self, code: u32) -> Option<char> {
        match &self.table {
            PredefinedTable::Ranges(ranges) => PredefinedTable::covers(ranges, code)
                .then(|| core::char::from_u32(code))
                .flatten(),
            PredefinedTable::Codes(entries) => {
                let code = u16::try_from(code).ok()?;
                entries
                    .binary_search_by_key(&code, |&(key, _)| key)
                    .ok()
                    .map(|index| entries[index].1)
            }
        }
    }

    /// The CID a character code maps to at its code width.
    pub fn cid(&self, code: u32, length: u8) -> Option<u32> {
        if self.vertical
            && let Some(cid) = self.cids.vertical_cid(code, length)
        {
            return Some(cid);
        }
        self.cids.cid(code, length)
    }

    /// Whether this table carries rendering mappings, rather than text only.
    pub fn has_cid_mappings(&self) -> bool {
        !self.cids.mappings.is_empty()
    }

    /// Whether this predefined CMap selects vertical writing.
    pub fn vertical(&self) -> bool {
        self.vertical
    }

    /// Iterate character codes using the predefined CMap's actual code space.
    pub fn decode<'a>(&'a self, bytes: &'a [u8]) -> Codes<'a> {
        Codes {
            cids: &self.cids,
            bytes,
            position: 0,
        }
    }

    pub(crate) fn code_at(&self, bytes: &[u8], position: usize) -> Option<(u32, u8, usize)> {
        if self.has_cid_mappings() {
            return self.cids.code_at(bytes, position);
        }
        // Text-only tables retain the extraction decoder's legacy splitting.
        let lengths = self.code_lengths();
        let narrowest = lengths.first().copied()?;
        let try_width = |width: u8| -> Option<(u32, u8, usize)> {
            let end = position.checked_add(usize::from(width))?;
            if end > bytes.len() {
                return None;
            }
            let code = pack(&bytes[position..end]);
            (lengths.len() == 1 || self.text(code, width).is_some()).then_some((code, width, end))
        };
        if lengths.len() == 1 {
            return try_width(narrowest);
        }
        for &width in lengths.iter().rev() {
            if let Some(found) = try_width(width) {
                return Some(found);
            }
        }
        None
    }
}

fn pack(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0_u32, |value, byte| (value << 8) | u32::from(*byte))
}

/// An iterator over the character codes in a byte string.
#[derive(Debug, Clone)]
pub struct Codes<'a> {
    cids: &'a Cids,
    bytes: &'a [u8],
    position: usize,
}

impl Iterator for Codes<'_> {
    type Item = (u32, u8);

    fn next(&mut self) -> Option<Self::Item> {
        while self.position < self.bytes.len() {
            if let Some((code, length, next)) = self.cids.code_at(self.bytes, self.position) {
                self.position = next;
                return Some((code, length));
            }
            let narrowest = self
                .cids
                .lengths
                .first()
                .copied()
                .map_or(1, usize::from)
                .max(1);
            self.position = self
                .position
                .saturating_add(narrowest)
                .min(self.bytes.len());
        }
        None
    }
}

/// Locate the appendix preceding the eight-byte length/magic footer.
fn payload(data: &[u8]) -> Option<&[u8]> {
    let footer = data.len().checked_sub(8)?;
    if data.get(footer + 4..) != Some(b"P2CC".as_slice()) {
        return None;
    }
    let length = u32::from_be_bytes(data.get(footer..footer + 4)?.try_into().ok()?) as usize;
    let start = footer.checked_sub(length)?;
    if data.get(start..start + 5)? != [0x80; 5] {
        return None;
    }
    data.get(start + 5..footer)
}

fn parse(data: &[u8]) -> Option<Cids> {
    let space_count = usize::from(*data.first()?);
    let mapping_count = usize::from(u16::from_be_bytes(data.get(2..4)?.try_into().ok()?));
    let mut position = 4;
    let mut spaces = Vec::with_capacity(space_count);
    let mut previous = 0_u32;
    for _ in 0..space_count {
        let length = *data.get(position)?;
        position += 1;
        let (delta, after) = read_varint(data, position)?;
        position = after;
        let (span, after) = read_varint(data, position)?;
        position = after;
        let low = previous.checked_add(delta)?;
        let high = low.checked_add(span)?;
        spaces.push(CodeSpace { length, low, high });
        previous = low;
    }
    let (mut mappings, after) = parse_ranges(data, position, mapping_count)?;
    position = after;
    let vertical_start = mappings.len();
    let mut lengths = Vec::with_capacity(space_count);
    for space in &spaces {
        if !lengths.contains(&space.length) {
            lengths.push(space.length);
        }
    }
    lengths.sort_unstable();
    if position < data.len() {
        let count = usize::from(u16::from_be_bytes(
            data.get(position..position + 2)?.try_into().ok()?,
        ));
        position += 2;
        let (ranges, after) = parse_ranges(data, position, count)?;
        mappings.extend(ranges);
        position = after;
    }
    if position != data.len() {
        return None;
    }
    Some(Cids {
        spaces,
        mappings,
        lengths: lengths.into_boxed_slice(),
        vertical_start,
    })
}

fn parse_ranges(data: &[u8], mut position: usize, count: usize) -> Option<(Vec<CidRange>, usize)> {
    let mut ranges = Vec::with_capacity(count);
    let mut previous = 0_u32;
    let mut previous_cid = 0_u32;
    for _ in 0..count {
        let length = *data.get(position)?;
        position += 1;
        let (delta, after) = read_varint(data, position)?;
        position = after;
        let (span, after) = read_varint(data, position)?;
        position = after;
        let (zigzag, after) = read_varint(data, position)?;
        position = after;
        let low = previous.checked_add(delta)?;
        let high = low.checked_add(span)?;
        let cid_delta = i64::from(zigzag >> 1) ^ -i64::from(zigzag & 1);
        let first_cid = i64::from(previous_cid)
            .checked_add(cid_delta)
            .and_then(|value| u32::try_from(value).ok())?;
        ranges.push(CidRange {
            length,
            low,
            high,
            first_cid,
        });
        previous = low;
        previous_cid = first_cid;
    }
    Some((ranges, position))
}

fn read_varint(data: &[u8], mut position: usize) -> Option<(u32, usize)> {
    let mut value = 0_u32;
    let mut shift = 0;
    loop {
        let byte = *data.get(position)?;
        position += 1;
        value |= u32::from(byte & 0x7f).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            return Some((value, position));
        }
        shift += 7;
        if shift >= 32 {
            return None;
        }
    }
}
