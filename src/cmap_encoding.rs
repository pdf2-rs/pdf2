//! Embedded encoding CMaps (`9.7.5`), enough to map character codes to CIDs.
//!
//! A Type 0 font's `/Encoding` may be a CMap stream that declares the code space
//! (`begincodespacerange`), maps codes to CIDs (`begincidrange`, `begincidchar`),
//! inherits a base CMap (`usecmap`) and states a writing mode (`/WMode`). The
//! parser is bounded: [`MAX_MAPPINGS`] mappings and [`MAX_CODESPACE_RANGES`]
//! code space ranges are checked before expansion, arithmetic is checked, and
//! malformed input is an [`Error::Malformed`].

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::cmap::{MAX_CODESPACE_RANGES, MAX_MAPPINGS, Predefined};
use crate::error::{Error, Result};

mod lexer;
use lexer::{Lexer, Token};

/// A code's widest allowed width in bytes: `1..=4` per `9.7.5`.
const MAX_CODE_BYTES: usize = 4;

/// One code space range: codes of `length` bytes between `low` and `high`.
#[derive(Debug, Clone, Copy)]
struct CodeSpaceRange {
    length: u8,
    low: u32,
    high: u32,
}

/// The CMap a `usecmap` inherits from.
#[derive(Debug, Clone)]
enum Base {
    /// `Identity-H` or `Identity-V`: codes map to themselves.
    Identity {
        /// Whether the base name is `Identity-V`.
        vertical: bool,
    },
    /// A shipped predefined CMap, whose text table can supply extraction text.
    Predefined {
        /// The generated code-to-text table, which carries its writing mode.
        map: Predefined,
    },
}

impl Base {
    fn vertical(&self) -> bool {
        match self {
            Self::Identity { vertical } => *vertical,
            Self::Predefined { map } => map.vertical,
        }
    }
}

/// A parsed embedded encoding CMap.
#[derive(Debug, Clone)]
pub struct EncodingCMap {
    /// Explicit code -> CID mappings, keyed by width and big-endian code.
    mappings: BTreeMap<(u8, u32), u32>,
    /// Code space ranges from `begincodespacerange`.
    ranges: Vec<CodeSpaceRange>,
    /// Allowed code widths, ascending, without duplicates.
    code_lengths: Vec<u8>,
    /// The CMap inherited through `usecmap`, when one is named.
    base: Option<Base>,
    /// `/WMode` as written in the CMap program, when present.
    wmode: Option<u8>,
}

impl EncodingCMap {
    /// Parse a decoded embedded encoding CMap stream.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`] when the program is unterminated, an operand is the
    /// wrong kind for its section, a code is wider than four bytes, a range's
    /// bounds are reversed, a WMode is not 0 or 1, there is no code space and no
    /// usable `usecmap` base, or a bound in this module is exceeded.
    ///
    /// [`Error::Unsupported`] when `usecmap` names a base this build does not
    /// ship.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut mappings: Vec<((u8, u32), u32)> = Vec::new();
        let mut ranges: Vec<CodeSpaceRange> = Vec::new();
        let mut base: Option<Base> = None;
        let mut wmode: Option<u8> = None;
        let mut ranges_seen: u32 = 0;
        let mut lexer = Lexer::new(data);
        let mut pending_name: Option<Vec<u8>> = None;
        let mut pending_wmode = false;
        while let Some(token) = lexer.next_token()? {
            if pending_wmode {
                match token {
                    Token::Integer(value) if value == 0 || value == 1 => {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        {
                            wmode = Some(value as u8);
                        }
                        pending_wmode = false;
                        continue;
                    }
                    _ => return Err(Error::malformed("WMode needs 0 or 1")),
                }
            }
            if let Token::Keyword(keyword) = &token
                && keyword == b"usecmap"
            {
                let Some(name) = pending_name.take() else {
                    return Err(Error::malformed("usecmap needs a base CMap name"));
                };
                base = Some(resolve_base(&name)?);
                continue;
            }
            match token {
                Token::Name(name) if name == b"WMode" => {
                    pending_name = None;
                    pending_wmode = true;
                }
                Token::Name(name) => pending_name = Some(name),
                Token::Keyword(keyword) if keyword == b"begincodespacerange" => {
                    pending_name = None;
                    read_codespace(&mut lexer, &mut ranges, &mut ranges_seen)?;
                }
                Token::Keyword(keyword) if keyword == b"begincidrange" => {
                    pending_name = None;
                    read_cidrange(&mut lexer, &mut mappings)?;
                }
                Token::Keyword(keyword) if keyword == b"begincidchar" => {
                    pending_name = None;
                    read_cidchar(&mut lexer, &mut mappings)?;
                }
                _ => pending_name = None,
            }
        }
        if ranges.is_empty() && base.is_none() {
            return Err(Error::malformed("an encoding CMap without a codespace"));
        }
        let mut code_lengths: Vec<u8> = ranges.iter().map(|range| range.length).collect();
        if code_lengths.is_empty() {
            match &base {
                Some(Base::Identity { .. }) => code_lengths.push(2),
                Some(Base::Predefined { map }) => {
                    code_lengths.extend_from_slice(map.code_lengths());
                }
                None => return Err(Error::malformed("an encoding CMap without a codespace")),
            }
        }
        code_lengths.sort_unstable();
        code_lengths.dedup();
        compact(&mut mappings);
        Ok(Self {
            mappings: mappings.into_iter().collect(),
            ranges,
            code_lengths,
            base,
            wmode,
        })
    }

    /// The CID `code` maps to, when the CMap (or an identity `usecmap` base)
    /// maps it at that width.
    pub fn cid(&self, code: u32, length: u8) -> Option<u32> {
        if let Some(cid) = self.mappings.get(&(length, code)) {
            return Some(*cid);
        }
        match &self.base {
            Some(Base::Identity { .. }) if self.code_lengths.contains(&length) => Some(code),
            _ => None,
        }
    }

    /// The code widths the CMap's code space allows, ascending.
    pub fn code_lengths(&self) -> &[u8] {
        &self.code_lengths
    }

    /// The widest code the code space allows, at most four bytes.
    pub fn max_code_length(&self) -> u8 {
        self.code_lengths.last().copied().unwrap_or(2)
    }

    /// The writing mode: 1 for vertical, 0 for horizontal.
    pub fn wmode(&self) -> u8 {
        self.wmode
            .or_else(|| self.base.as_ref().map(|base| u8::from(base.vertical())))
            .unwrap_or(0)
    }

    /// Whether the CMap writes vertically (`/WMode 1` or a vertical base).
    pub fn vertical(&self) -> bool {
        self.wmode() == 1
    }

    /// The character the inherited predefined CMap maps `code` to, when the
    /// `usecmap` base is a shipped predefined CMap.
    pub fn text(&self, code: u32, length: u8) -> Option<char> {
        match &self.base {
            Some(Base::Predefined { map }) => map.text(code, length),
            _ => None,
        }
    }

    /// Whether extraction can take text from the inherited predefined CMap.
    pub(crate) fn has_text_table(&self) -> bool {
        matches!(self.base, Some(Base::Predefined { .. }))
    }

    /// Iterate the codes in `bytes`, split by this CMap's code space.
    ///
    /// The longest matching code space wins. Bytes that match no code space are
    /// skipped by the narrowest allowed width so malformed input cannot stall.
    pub fn decode<'a>(&'a self, bytes: &'a [u8]) -> DecodedCodes<'a> {
        DecodedCodes {
            cmap: self,
            bytes,
            position: 0,
        }
    }

    /// The code at `position` in `bytes`, with its width and the position after
    /// it, or `None` when no code space matches there.
    pub(crate) fn code_at(&self, bytes: &[u8], position: usize) -> Option<(u32, u8, usize)> {
        let lengths = self.code_lengths();
        if !self.ranges.is_empty() {
            for &length in lengths.iter().rev() {
                let width = usize::from(length);
                let end = position.checked_add(width)?;
                if end > bytes.len() {
                    continue;
                }
                let code = pack(&bytes[position..end]);
                if self
                    .ranges
                    .iter()
                    .any(|range| range.length == length && range.low <= code && code <= range.high)
                {
                    return Some((code, length, end));
                }
            }
            return None;
        }
        match &self.base {
            Some(Base::Identity { .. }) => {
                let end = position.checked_add(2)?;
                if end > bytes.len() {
                    return None;
                }
                Some((pack(&bytes[position..end]), 2, end))
            }
            Some(Base::Predefined { map }) => {
                let base_lengths = map.code_lengths();
                let narrowest = base_lengths.first().copied()?;
                let try_width = |width: u8| -> Option<(u32, u8, usize)> {
                    let end = position.checked_add(usize::from(width))?;
                    if end > bytes.len() {
                        return None;
                    }
                    let code = pack(&bytes[position..end]);
                    (base_lengths.len() == 1 || map.text(code, width).is_some())
                        .then_some((code, width, end))
                };
                if base_lengths.len() == 1 {
                    return try_width(narrowest);
                }
                for &width in base_lengths.iter().rev() {
                    if let Some(found) = try_width(width) {
                        return Some(found);
                    }
                }
                None
            }
            None => None,
        }
    }
}

/// An iterator over the codes in a byte string, split by an [`EncodingCMap`].
#[derive(Debug, Clone)]
pub struct DecodedCodes<'a> {
    cmap: &'a EncodingCMap,
    bytes: &'a [u8],
    position: usize,
}

impl Iterator for DecodedCodes<'_> {
    type Item = (u32, u8);

    fn next(&mut self) -> Option<Self::Item> {
        while self.position < self.bytes.len() {
            if let Some((code, length, next)) = self.cmap.code_at(self.bytes, self.position) {
                self.position = next;
                return Some((code, length));
            }
            let narrowest = self
                .cmap
                .code_lengths
                .first()
                .copied()
                .map_or(1, usize::from)
                .max(1);
            self.position = self
                .position
                .saturating_add(narrowest)
                .min(self.bytes.len());
            if self.position >= self.bytes.len() {
                break;
            }
        }
        None
    }
}

fn resolve_base(name: &[u8]) -> Result<Base> {
    if name == b"Identity-H" {
        return Ok(Base::Identity { vertical: false });
    }
    if name == b"Identity-V" {
        return Ok(Base::Identity { vertical: true });
    }
    if let Some(map) = Predefined::by_name(name) {
        return Ok(Base::Predefined { map });
    }
    Err(Error::Unsupported {
        what: "an encoding CMap whose usecmap base is not shipped",
    })
}

fn read_codespace(
    lexer: &mut Lexer<'_>,
    ranges: &mut Vec<CodeSpaceRange>,
    seen: &mut u32,
) -> Result<()> {
    loop {
        match lexer.next_token()? {
            None => return Err(Error::malformed("codespacerange without its end")),
            Some(Token::Keyword(keyword)) if keyword == b"endcodespacerange" => return Ok(()),
            Some(Token::Hex(low)) => {
                let Some(Token::Hex(high)) = lexer.next_token()? else {
                    return Err(Error::malformed("codespacerange needs a second bound"));
                };
                if low.len() != high.len() || low.is_empty() || low.len() > MAX_CODE_BYTES {
                    return Err(Error::malformed(
                        "codespacerange bounds need one width of 1 to 4 bytes",
                    ));
                }
                let length = u8::try_from(low.len())
                    .map_err(|_| Error::malformed("codespacerange bounds are too wide"))?;
                let low = pack(&low);
                let high = pack(&high);
                if low > high {
                    return Err(Error::malformed("codespacerange bounds are reversed"));
                }
                *seen = seen
                    .checked_add(1)
                    .filter(|count| *count <= MAX_CODESPACE_RANGES)
                    .ok_or_else(|| Error::malformed("too many codespace ranges"))?;
                ranges.push(CodeSpaceRange { length, low, high });
            }
            Some(_) => return Err(Error::malformed("codespacerange needs a bound")),
        }
    }
}

fn read_cidrange(lexer: &mut Lexer<'_>, mappings: &mut Vec<((u8, u32), u32)>) -> Result<()> {
    loop {
        match lexer.next_token()? {
            None => return Err(Error::malformed("cidrange without its end")),
            Some(Token::Keyword(keyword)) if keyword == b"endcidrange" => return Ok(()),
            Some(Token::Hex(low)) => {
                let Some(Token::Hex(high)) = lexer.next_token()? else {
                    return Err(Error::malformed("cidrange needs an upper bound"));
                };
                parse_hex_bounds(&low, &high)?;
                let Some(Token::Integer(cid)) = lexer.next_token()? else {
                    return Err(Error::malformed("cidrange needs a CID"));
                };
                let cid = u32::try_from(cid)
                    .map_err(|_| Error::malformed("cidrange CID must be non-negative"))?;
                let width = u8::try_from(low.len())
                    .map_err(|_| Error::malformed("cidrange bounds are too wide"))?;
                let first = pack(&low);
                let last = pack(&high);
                let count = u64::from(last) - u64::from(first) + 1;
                if count > u64::from(MAX_MAPPINGS) {
                    return Err(Error::malformed("cidrange asks for too many mappings"));
                }
                let count = usize::try_from(count)
                    .map_err(|_| Error::malformed("cidrange asks for too many mappings"))?;
                if mappings
                    .len()
                    .checked_add(count)
                    .is_none_or(|total| total > MAX_MAPPINGS as usize)
                {
                    // Duplicate keys may have grown the staging vector; the
                    // bound is on distinct mappings, as it was on the map.
                    compact(mappings);
                    if mappings
                        .len()
                        .checked_add(count)
                        .is_none_or(|total| total > MAX_MAPPINGS as usize)
                    {
                        return Err(Error::malformed("too many mappings"));
                    }
                }
                // Check every destination before inserting any.
                let span = last - first;
                u64::from(cid)
                    .checked_add(u64::from(span))
                    .filter(|last_cid| *last_cid <= u64::from(u32::MAX))
                    .ok_or_else(|| Error::malformed("cidrange CID overflows"))?;
                for offset in 0..=span {
                    let code = first + offset;
                    let value = cid + offset;
                    insert(mappings, width, code, value)?;
                }
            }
            Some(_) => return Err(Error::malformed("cidrange needs a lower bound")),
        }
    }
}

fn read_cidchar(lexer: &mut Lexer<'_>, mappings: &mut Vec<((u8, u32), u32)>) -> Result<()> {
    loop {
        match lexer.next_token()? {
            None => return Err(Error::malformed("cidchar without its end")),
            Some(Token::Keyword(keyword)) if keyword == b"endcidchar" => return Ok(()),
            Some(Token::Hex(source)) => {
                if source.is_empty() || source.len() > MAX_CODE_BYTES {
                    return Err(Error::malformed("cidchar source must be 1 to 4 bytes"));
                }
                let width = u8::try_from(source.len())
                    .map_err(|_| Error::malformed("cidchar source is too wide"))?;
                let Some(Token::Integer(cid)) = lexer.next_token()? else {
                    return Err(Error::malformed("cidchar needs a CID"));
                };
                let cid = u32::try_from(cid)
                    .map_err(|_| Error::malformed("cidchar CID must be non-negative"))?;
                insert(mappings, width, pack(&source), cid)?;
            }
            Some(_) => return Err(Error::malformed("cidchar needs a source")),
        }
    }
}

fn parse_hex_bounds(low: &[u8], high: &[u8]) -> Result<()> {
    if low.len() != high.len() || low.is_empty() || low.len() > MAX_CODE_BYTES {
        return Err(Error::malformed(
            "cidrange bounds need one width of 1 to 4 bytes",
        ));
    }
    if pack(low) > pack(high) {
        return Err(Error::malformed("cidrange bounds are reversed"));
    }
    Ok(())
}

/// Sort mappings by `(width, code)` and keep the last value for each key.
fn compact(mappings: &mut Vec<((u8, u32), u32)>) {
    if !mappings.is_sorted_by_key(|entry| entry.0) {
        mappings.sort_by_key(|entry| entry.0);
    }
    let mut write = 0;
    let mut read = 0;
    while read < mappings.len() {
        let key = mappings[read].0;
        let mut last = read;
        read += 1;
        while read < mappings.len() && mappings[read].0 == key {
            last = read;
            read += 1;
        }
        if write != last {
            mappings.swap(write, last);
        }
        write += 1;
    }
    mappings.truncate(write);
}

fn insert(mappings: &mut Vec<((u8, u32), u32)>, width: u8, code: u32, cid: u32) -> Result<()> {
    mappings.push(((width, code), cid));
    // Only a map at the bound pays the compaction: a duplicate key may
    // replace its value at the bound, a new key may not grow past it.
    if mappings.len() > MAX_MAPPINGS as usize {
        compact(mappings);
        if mappings.len() > MAX_MAPPINGS as usize {
            return Err(Error::malformed("too many mappings"));
        }
    }
    Ok(())
}

fn pack(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0_u32, |value, &byte| (value << 8) | u32::from(byte))
}
