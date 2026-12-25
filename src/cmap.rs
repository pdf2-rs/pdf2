//! `/ToUnicode` CMaps (`9.10.3`), enough to map character codes to text.
//!
//! A `/ToUnicode` CMap has `begincodespacerange`, `beginbfchar` and `beginbfrange`
//! sections, read here by a byte-level lexer because the traps are in the bytes.
//! The parser is bounded: [`MAX_MAPPINGS`] entries, [`MAX_MAPPING_TEXT_BYTES`]
//! of mapped text and [`MAX_CODESPACE_RANGES`] code space ranges are checked
//! before expansion, and malformed input is an [`Error::Malformed`]. Predefined
//! CMaps are generated into `src/data/` by
//! `cargo xtask cmaps` from Adobe's BSD-3-Clause CMap resources.

use alloc::vec::Vec;

use crate::error::{Error, Result};

#[path = "cmap_decode.rs"]
mod decode_support;
use self::decode_support::{
    HexBytes, Lexer, PredefinedTable, Text, Token, decode, decode_bytes, decode_unit, increment_be,
    pack,
};

/// The most entries a CMap may map, across `bfchar` and `bfrange`.
pub(crate) const MAX_MAPPINGS: u32 = 1 << 20;

/// The most `codespacerange` pairs a CMap may declare.
pub(crate) const MAX_CODESPACE_RANGES: u32 = 1 << 16;

/// The most bytes of mapped text a CMap may produce, across `bfchar` and
/// `bfrange`. A single `bfrange` destination is repeated for every code in its
/// domain, so a few-kilobyte stream could otherwise expand to gigabytes of
/// strings even while the mapping count stays under [`MAX_MAPPINGS`].
const MAX_MAPPING_TEXT_BYTES: usize = 16 << 20;

/// A code's widest allowed width in bytes: `1..=4` per `9.10.3`.
const MAX_CODE_BYTES: usize = 4;

/// Character codes mapped to the text they stand for.
#[derive(Debug, Clone)]
pub(crate) struct ToUnicode {
    /// Mappings, sorted by code width and code value (big-endian).
    mappings: Vec<((u8, u32), Text)>,
    /// Direct index for one-byte codes: `mappings` index plus one, or zero
    /// when the code is unmapped. One-byte keys are at most 256, so they are
    /// all in the table and the per-glyph binary search is skipped. Boxed so
    /// a composite font's `CodeMap` does not carry the table inline.
    single: alloc::boxed::Box<[u16; 256]>,
    /// Code widths the code space allows, ascending, without duplicates.
    code_lengths: Vec<u8>,
    /// Whether every printable ASCII code maps to the same character.
    ascii_identity: bool,
}

/// A predefined CMap's code → text table (`P2CV`/`P2VR`), generated at build time:
/// a code-width header and `u16` count precede varint entries.
#[derive(Debug, Clone)]
pub(crate) struct Predefined {
    /// The generated table's entries, indexed once when the CMap is loaded.
    table: PredefinedTable,
    /// Allowed code widths, ascending.
    lengths: &'static [u8],
    /// Whether the CMap writes vertically (an Adobe `-V` name).
    pub(crate) vertical: bool,
}

const JAPAN1_90MS_RKSJ: &[u8] = include_bytes!("data/japan1_90ms_rksj.bin");
const JAPAN1_UNIJIS_UCS2: &[u8] = include_bytes!("data/japan1_unijis_ucs2.bin");
const JAPAN1_EUC_H: &[u8] = include_bytes!("data/japan1_euc_h.bin");
const JAPAN1_RKSJ_H: &[u8] = include_bytes!("data/japan1_rksj_h.bin");
const JAPAN1_78_RKSJ_H: &[u8] = include_bytes!("data/japan1_78_rksj_h.bin");
const JAPAN1_78_EUC_H: &[u8] = include_bytes!("data/japan1_78_euc_h.bin");
const JAPAN1_83PV_RKSJ_H: &[u8] = include_bytes!("data/japan1_83pv_rksj_h.bin");
const JAPAN1_90PV_RKSJ_H: &[u8] = include_bytes!("data/japan1_90pv_rksj_h.bin");
const JAPAN1_78_H: &[u8] = include_bytes!("data/japan1_78_h.bin");
const JAPAN1_EXT_H: &[u8] = include_bytes!("data/japan1_ext_h.bin");
const JAPAN1_78MS_RKSJ_H: &[u8] = include_bytes!("data/japan1_78ms_rksj_h.bin");
const JAPAN1_90MSP_RKSJ_H: &[u8] = include_bytes!("data/japan1_90msp_rksj_h.bin");
const JAPAN1_ADD_RKSJ_H: &[u8] = include_bytes!("data/japan1_add_rksj_h.bin");
const JAPAN1_EXT_RKSJ_H: &[u8] = include_bytes!("data/japan1_ext_rksj_h.bin");
const JAPAN1_ADD_H: &[u8] = include_bytes!("data/japan1_add_h.bin");
const JAPAN1_NWP_H: &[u8] = include_bytes!("data/japan1_nwp_h.bin");
#[cfg(feature = "gbk")]
const GB1_GBK_EUC_H: &[u8] = include_bytes!("data/gb1_gbk_euc_h.bin");
#[cfg(feature = "gbk")]
const GB1_GBPC_EUC_H: &[u8] = include_bytes!("data/gb1_gbpc_euc_h.bin");
#[cfg(feature = "gbk")]
const GB1_GB_EUC_H: &[u8] = include_bytes!("data/gb1_gb_euc_h.bin");
#[cfg(feature = "gbk")]
const GB1_GBK2K_H: &[u8] = include_bytes!("data/gb1_gbk2k_h.bin");
#[cfg(feature = "gbk")]
const GB1_GBT_EUC_H: &[u8] = include_bytes!("data/gb1_gbt_euc_h.bin");
#[cfg(feature = "gbk")]
const GB1_GBKP_EUC_H: &[u8] = include_bytes!("data/gb1_gbkp_euc_h.bin");
#[cfg(feature = "gbk")]
const GB1_GBT_PC_EUC_H: &[u8] = include_bytes!("data/gb1_gbt_pc_euc_h.bin");
#[cfg(feature = "gbk")]
const GB1_GBT_H: &[u8] = include_bytes!("data/gb1_gbt_h.bin");
#[cfg(feature = "gbk")]
const GB1_UNIGB_UCS2: &[u8] = include_bytes!("data/gb1_unigb_ucs2.bin");
#[cfg(feature = "cns")]
const CNS1_B5PC_H: &[u8] = include_bytes!("data/cns1_b5pc_h.bin");
#[cfg(feature = "cns")]
const CNS1_UNICNS_UCS2: &[u8] = include_bytes!("data/cns1_unicns_ucs2.bin");
#[cfg(feature = "cns")]
const CNS1_CNS_EUC_H: &[u8] = include_bytes!("data/cns1_cns_euc_h.bin");
#[cfg(feature = "cns")]
const CNS1_CNS_EUC_V: &[u8] = include_bytes!("data/cns1_cns_euc_v.bin");
#[cfg(feature = "cns")]
const CNS1_ETEN_B5_H: &[u8] = include_bytes!("data/cns1_eten_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_CNS1_H: &[u8] = include_bytes!("data/cns1_cns1_h.bin");
#[cfg(feature = "cns")]
const CNS1_B5_H: &[u8] = include_bytes!("data/cns1_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_CNS2_H: &[u8] = include_bytes!("data/cns1_cns2_h.bin");
#[cfg(feature = "cns")]
const CNS1_ETHK_B5_H: &[u8] = include_bytes!("data/cns1_ethk_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_HKDLA_B5_H: &[u8] = include_bytes!("data/cns1_hkdla_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_HKDLB_B5_H: &[u8] = include_bytes!("data/cns1_hkdlb_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_HKGCCS_B5_H: &[u8] = include_bytes!("data/cns1_hkgccs_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_HKM314_B5_H: &[u8] = include_bytes!("data/cns1_hkm314_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_HKM471_B5_H: &[u8] = include_bytes!("data/cns1_hkm471_b5_h.bin");
#[cfg(feature = "cns")]
const CNS1_HKSCS_B5_H: &[u8] = include_bytes!("data/cns1_hkscs_b5_h.bin");
#[cfg(feature = "korean")]
const KOREA1_KSCMS_UHC_H: &[u8] = include_bytes!("data/korea1_kscms_uhc_h.bin");
#[cfg(feature = "korean")]
const KOREA1_UNIKS_UCS2: &[u8] = include_bytes!("data/korea1_uniks_ucs2.bin");
#[cfg(feature = "korean")]
const KOREA1_KSC_H: &[u8] = include_bytes!("data/korea1_ksc_h.bin");
#[cfg(feature = "korean")]
const KOREA1_KSC_JOHAB_H: &[u8] = include_bytes!("data/korea1_ksc_johab_h.bin");
#[cfg(feature = "korean")]
const KOREA1_KSCMS_UHC_HW_H: &[u8] = include_bytes!("data/korea1_kscms_uhc_hw_h.bin");
#[cfg(feature = "korean")]
const KOREA1_KSCPC_EUC_H: &[u8] = include_bytes!("data/korea1_kscpc_euc_h.bin");
#[cfg(feature = "korean")]
const KOREA1_KSC_EUC_H: &[u8] = include_bytes!("data/korea1_ksc_euc_h.bin");

impl Predefined {
    /// The predefined CMap an `/Encoding` name asks for, when it is shipped.
    ///
    /// Names are compared case-insensitively, including vertical `-V` aliases.
    pub(crate) fn by_name(name: &[u8]) -> Option<Self> {
        let lowered = name.to_ascii_lowercase();
        let vertical = lowered.ends_with(b"-v");
        let stem = lowered.strip_suffix(if vertical { b"-v" } else { b"-h" })?;
        let data = match stem {
            b"90ms-rksj" => JAPAN1_90MS_RKSJ,
            b"unijis-ucs2" => JAPAN1_UNIJIS_UCS2,
            b"euc" => JAPAN1_EUC_H,
            b"rksj" => JAPAN1_RKSJ_H,
            b"78-rksj" => JAPAN1_78_RKSJ_H,
            b"78-euc" => JAPAN1_78_EUC_H,
            b"83pv-rksj" if !vertical => JAPAN1_83PV_RKSJ_H,
            b"90pv-rksj" => JAPAN1_90PV_RKSJ_H,
            b"78" => JAPAN1_78_H,
            b"ext" => JAPAN1_EXT_H,
            b"78ms-rksj" => JAPAN1_78MS_RKSJ_H,
            b"90msp-rksj" => JAPAN1_90MSP_RKSJ_H,
            b"add-rksj" => JAPAN1_ADD_RKSJ_H,
            b"ext-rksj" => JAPAN1_EXT_RKSJ_H,
            b"add" => JAPAN1_ADD_H,
            b"nwp" => JAPAN1_NWP_H,
            #[cfg(feature = "gbk")]
            b"gbk-euc" => GB1_GBK_EUC_H,
            #[cfg(feature = "gbk")]
            b"gbpc-euc" => GB1_GBPC_EUC_H,
            #[cfg(feature = "gbk")]
            b"gb-euc" => GB1_GB_EUC_H,
            #[cfg(feature = "gbk")]
            b"gbk2k" => GB1_GBK2K_H,
            #[cfg(feature = "gbk")]
            b"gbt-euc" => GB1_GBT_EUC_H,
            #[cfg(feature = "gbk")]
            b"gbkp-euc" => GB1_GBKP_EUC_H,
            #[cfg(feature = "gbk")]
            b"gbtpc-euc" => GB1_GBT_PC_EUC_H,
            #[cfg(feature = "gbk")]
            b"gbt" => GB1_GBT_H,
            #[cfg(feature = "gbk")]
            b"unigb-ucs2" => GB1_UNIGB_UCS2,
            #[cfg(feature = "cns")]
            b"b5pc" => CNS1_B5PC_H,
            #[cfg(feature = "cns")]
            b"unicns-ucs2" => CNS1_UNICNS_UCS2,
            #[cfg(feature = "cns")]
            b"cns-euc" if vertical => CNS1_CNS_EUC_V,
            #[cfg(feature = "cns")]
            b"cns-euc" => CNS1_CNS_EUC_H,
            #[cfg(feature = "cns")]
            b"eten-b5" => CNS1_ETEN_B5_H,
            #[cfg(feature = "cns")]
            b"cns1" => CNS1_CNS1_H,
            #[cfg(feature = "cns")]
            b"b5" => CNS1_B5_H,
            #[cfg(feature = "cns")]
            b"cns2" => CNS1_CNS2_H,
            #[cfg(feature = "cns")]
            b"ethk-b5" => CNS1_ETHK_B5_H,
            #[cfg(feature = "cns")]
            b"hkdla-b5" => CNS1_HKDLA_B5_H,
            #[cfg(feature = "cns")]
            b"hkdlb-b5" => CNS1_HKDLB_B5_H,
            #[cfg(feature = "cns")]
            b"hkgccs-b5" => CNS1_HKGCCS_B5_H,
            #[cfg(feature = "cns")]
            b"hkm314-b5" => CNS1_HKM314_B5_H,
            #[cfg(feature = "cns")]
            b"hkm471-b5" => CNS1_HKM471_B5_H,
            #[cfg(feature = "cns")]
            b"hkscs-b5" => CNS1_HKSCS_B5_H,
            #[cfg(feature = "korean")]
            b"kscms-uhc" => KOREA1_KSCMS_UHC_H,
            #[cfg(feature = "korean")]
            b"uniks-ucs2" => KOREA1_UNIKS_UCS2,
            #[cfg(feature = "korean")]
            b"kscms-uhc-hw" => KOREA1_KSCMS_UHC_HW_H,
            #[cfg(feature = "korean")]
            b"kscpc-euc" => KOREA1_KSCPC_EUC_H,
            #[cfg(feature = "korean")]
            b"ksc-euc" => KOREA1_KSC_EUC_H,
            #[cfg(feature = "korean")]
            b"ksc" => KOREA1_KSC_H,
            #[cfg(feature = "korean")]
            b"ksc-johab" => KOREA1_KSC_JOHAB_H,
            _ => return None,
        };
        let lengths = &data[4..6];
        Some(Self {
            table: PredefinedTable::new(data),
            lengths,
            vertical,
        })
    }

    pub(crate) fn from_generated(data: &'static [u8]) -> Self {
        Self {
            table: PredefinedTable::new(data),
            lengths: &data[4..6],
            vertical: false,
        }
    }

    /// The text a code stands for.
    pub(crate) fn text(&self, code: u32, length: u8) -> Option<char> {
        if !self.lengths.contains(&length) {
            return None;
        }
        self.code_text_inner(code, Some(length))
    }

    pub(crate) fn code_text(&self, code: u32) -> Option<char> {
        self.code_text_inner(code, None)
    }

    fn code_text_inner(&self, code: u32, length: Option<u8>) -> Option<char> {
        match &self.table {
            PredefinedTable::Ranges(ranges) => {
                // A code this CMap covers stands for the character with that value.
                PredefinedTable::covers(ranges, code)
                    .then(|| core::char::from_u32(code))
                    .flatten()
            }
            PredefinedTable::Codes(entries) => {
                let code = u16::try_from(code).ok()?;
                // A one-byte code space holds codes below 0x100 and a two-byte
                // one holds codes above it, so the width is part of the key.
                if length.is_some_and(|length| (length == 1) != (code < 0x100)) {
                    return None;
                }
                entries
                    .binary_search_by_key(&code, |&(key, _)| key)
                    .ok()
                    .map(|index| entries[index].1)
            }
        }
    }

    /// The code widths the CMap allows, ascending.
    pub(crate) fn code_lengths(&self) -> &[u8] {
        self.lengths
    }

    /// The widest code the CMap allows.
    pub(crate) fn max_code_length(&self) -> u8 {
        self.lengths.last().copied().unwrap_or(2)
    }
}

/// Read one little-endian base-128 varint, with the position after it.
fn read_varint(data: &[u8], mut position: usize) -> Option<(u32, usize)> {
    let mut value = 0_u32;
    let mut shift = 0;
    loop {
        let byte = *data.get(position)?;
        position += 1;
        value |= u32::from(byte & 0x7F).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            return Some((value, position));
        }
        shift += 7;
        if shift >= 32 {
            return None;
        }
    }
}

impl ToUnicode {
    /// Parse a decoded `/ToUnicode` stream.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`] when the program is unterminated, an operand is the
    /// wrong kind for its section, a code is wider than four bytes, a range's
    /// bounds are reversed or its array destination does not match its domain,
    /// or a bound in this module is exceeded.
    pub(crate) fn parse(data: &[u8]) -> Result<Self> {
        // A large `bfchar`/`bfrange` table costs at least a dozen bytes of
        // input per entry: sizing it from the stream avoids repeated doubling
        // copies without over-reserving for the short CMaps of small documents.
        let capacity = if data.len() >= 8 << 10 {
            data.len() / 14
        } else {
            0
        };
        let mut mappings: Vec<((u8, u32), Text)> = Vec::with_capacity(capacity);
        let mut lengths: Vec<u8> = Vec::new();
        let mut ranges: u32 = 0;
        let mut text_bytes = 0_usize;
        let mut lexer = Lexer::new(data);
        while let Some(token) = lexer.next_token()? {
            match token {
                Token::Keyword(keyword) if keyword == b"begincodespacerange" => {
                    ranges = read_codespace(&mut lexer, ranges, &mut lengths)?;
                }
                Token::Keyword(keyword) if keyword == b"beginbfchar" => {
                    read_bfchar(&mut lexer, &mut mappings, &mut text_bytes)?;
                }
                Token::Keyword(keyword) if keyword == b"beginbfrange" => {
                    read_bfrange(&mut lexer, &mut mappings, &mut text_bytes)?;
                }
                _ => {}
            }
        }
        if lengths.is_empty() {
            return Err(Error::malformed("a /ToUnicode CMap without a codespace"));
        }
        lengths.sort_unstable();
        lengths.dedup();
        compact(&mut mappings);
        let mut single = alloc::boxed::Box::new([0_u16; 256]);
        for (index, ((width, code), _)) in mappings.iter().enumerate() {
            if *width == 1 && *code < 256 {
                single[*code as usize] = u16::try_from(index + 1).unwrap_or(0);
            }
        }
        let ascii_identity = (0x20_u8..=0x7e).all(|code| {
            let slot = usize::from(single[usize::from(code)]);
            if slot == 0 {
                return false;
            }
            let text = mappings[slot - 1].1.as_str().as_bytes();
            text.len() == 1 && text[0] == code
        });
        Ok(Self {
            mappings,
            single,
            code_lengths: lengths,
            ascii_identity,
        })
    }

    /// Whether every printable ASCII code maps to itself.
    pub(crate) fn ascii_identity(&self) -> bool {
        self.ascii_identity
    }

    /// The text `code` stands for, when the CMap maps it.
    ///
    /// `length` is the code's width in bytes, as the code space dictates.
    pub(crate) fn text(&self, code: u32, length: u8) -> Option<&str> {
        if length == 1 && code < 256 {
            let slot = usize::from(self.single[code as usize]);
            return (slot != 0).then(|| self.mappings[slot - 1].1.as_str());
        }
        let key = (length, code);
        self.mappings
            .binary_search_by_key(&key, |entry| entry.0)
            .ok()
            .map(|index| self.mappings[index].1.as_str())
    }

    /// The code widths the CMap's code space allows, ascending.
    pub(crate) fn code_lengths(&self) -> &[u8] {
        &self.code_lengths
    }

    /// The widest code the code space allows, at most four bytes.
    pub(crate) fn max_code_length(&self) -> u8 {
        self.code_lengths.last().copied().unwrap_or(1)
    }

    /// How many codes the CMap maps, for tests and diagnostics.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.mappings.len()
    }
}

fn read_codespace(lexer: &mut Lexer<'_>, mut ranges: u32, lengths: &mut Vec<u8>) -> Result<u32> {
    loop {
        match lexer.next_token()? {
            None => return Err(Error::malformed("codespacerange without its end")),
            Some(Token::Keyword(keyword)) if keyword == b"endcodespacerange" => return Ok(ranges),
            Some(Token::Hex { len: low, .. }) => {
                let Some(Token::Hex { len: high, .. }) = lexer.next_token()? else {
                    return Err(Error::malformed("codespacerange needs a second bound"));
                };
                if low != high || low == 0 || low > MAX_CODE_BYTES {
                    return Err(Error::malformed(
                        "codespacerange bounds need one width of 1 to 4 bytes",
                    ));
                }
                ranges = ranges
                    .checked_add(1)
                    .filter(|ranges| *ranges <= MAX_CODESPACE_RANGES)
                    .ok_or_else(|| Error::malformed("too many codespace ranges"))?;
                lengths.push(u8::try_from(low).map_err(|_| {
                    Error::malformed("codespacerange bounds need one width of 1 to 4 bytes")
                })?);
            }
            Some(_) => return Err(Error::malformed("codespacerange needs a bound")),
        }
    }
}

fn read_bfchar(
    lexer: &mut Lexer<'_>,
    mappings: &mut Vec<((u8, u32), Text)>,
    text_bytes: &mut usize,
) -> Result<()> {
    loop {
        let ((source, len), (destination, destination_len)) =
            if let Some(pair) = lexer.try_hex_pair() {
                pair
            } else {
                match lexer.next_token()? {
                    None => return Err(Error::malformed("bfchar without its end")),
                    Some(Token::Keyword(keyword)) if keyword == b"endbfchar" => return Ok(()),
                    Some(Token::Hex {
                        digits: source,
                        len,
                    }) => {
                        let Some(Token::Hex {
                            digits: destination,
                            len: destination_len,
                        }) = lexer.next_token()?
                        else {
                            return Err(Error::malformed("bfchar needs a destination"));
                        };
                        ((source, len), (destination, destination_len))
                    }
                    Some(_) => return Err(Error::malformed("bfchar needs a source")),
                }
            };
        if len == 0 || len > MAX_CODE_BYTES {
            return Err(Error::malformed("bfchar source must be 1 to 4 bytes"));
        }
        let width = u8::try_from(len)
            .map_err(|_| Error::malformed("bfchar source must be 1 to 4 bytes"))?;
        insert(
            mappings,
            width,
            pack(source),
            decode(destination, destination_len),
            text_bytes,
        )?;
    }
}

fn read_bfrange(
    lexer: &mut Lexer<'_>,
    mappings: &mut Vec<((u8, u32), Text)>,
    text_bytes: &mut usize,
) -> Result<()> {
    loop {
        match lexer.next_token()? {
            None => return Err(Error::malformed("bfrange without its end")),
            Some(Token::Keyword(keyword)) if keyword == b"endbfrange" => return Ok(()),
            Some(Token::Hex { digits, len }) => {
                read_one_range(lexer, mappings, digits, len, text_bytes)?;
            }
            Some(_) => return Err(Error::malformed("bfrange needs a lower bound")),
        }
    }
}

fn read_one_range(
    lexer: &mut Lexer<'_>,
    mappings: &mut Vec<((u8, u32), Text)>,
    low: &[u8],
    low_len: usize,
    text_bytes: &mut usize,
) -> Result<()> {
    let Some(Token::Hex {
        digits: high,
        len: high_len,
    }) = lexer.next_token()?
    else {
        return Err(Error::malformed("bfrange needs an upper bound"));
    };
    if low_len != high_len || low_len == 0 || low_len > MAX_CODE_BYTES {
        return Err(Error::malformed(
            "bfrange bounds need one width of 1 to 4 bytes",
        ));
    }
    let width = u8::try_from(low_len)
        .map_err(|_| Error::malformed("bfrange bounds need one width of 1 to 4 bytes"))?;
    let first = pack(low);
    let last = pack(high);
    if first > last {
        return Err(Error::malformed("bfrange bounds are reversed"));
    }
    let count = u64::from(last) - u64::from(first) + 1; // 4-byte bounds can span 2^32 codes
    if count > u64::from(MAX_MAPPINGS) {
        return Err(Error::malformed("bfrange asks for too many mappings"));
    }
    match lexer.next_token()? {
        Some(Token::Hex { digits, len }) => {
            let mut value: Vec<u8> = HexBytes::new(digits).take(len).collect();
            // One destination is emitted for every code in the range, and
            // each byte yields at least half a text byte (UTF-16BE) or one
            // (odd-length Latin-1). Refuse an obviously over-budget range
            // before the loop rather than after allocating up to the budget.
            let min_text = if value.len().is_multiple_of(2) {
                value.len() / 2
            } else {
                value.len()
            };
            if min_text
                .checked_mul(usize::try_from(count).unwrap_or(usize::MAX))
                .is_none_or(|total| total > MAX_MAPPING_TEXT_BYTES)
            {
                return Err(Error::TooMany {
                    what: "a /ToUnicode map's text",
                    limit: MAX_MAPPING_TEXT_BYTES,
                });
            }
            if value.len() == 2 {
                // A two-byte destination is one UTF-16BE code unit: increment
                // the unit directly instead of decoding a byte Vec per code.
                let mut unit = u16::from_be_bytes([value[0], value[1]]);
                for code in first..=last {
                    insert(mappings, width, code, decode_unit(unit), text_bytes)?;
                    let (next, wrapped) = unit.overflowing_add(1);
                    if wrapped {
                        break;
                    }
                    unit = next;
                }
            } else {
                for code in first..=last {
                    insert(mappings, width, code, decode_bytes(&value), text_bytes)?;
                    // The destination's last byte is incremented per `9.10.3`; the
                    // carry keeps a two-byte destination sane past 0xFF, which the
                    // standard leaves undefined but writers still rely on.
                    if !increment_be(&mut value) {
                        break;
                    }
                }
            }
        }
        Some(Token::ArrayOpen) => {
            let mut read = 0_u64; // count entries: first + read cannot overflow a u32
            loop {
                match lexer.next_token()? {
                    None => return Err(Error::malformed("bfrange array is not closed")),
                    Some(Token::ArrayClose) => break,
                    Some(Token::Hex { digits, len }) => {
                        if read >= count {
                            return Err(Error::malformed(
                                "bfrange array has more entries than its domain",
                            ));
                        }
                        insert(
                            mappings,
                            width,
                            first + read as u32,
                            decode(digits, len),
                            text_bytes,
                        )?;
                        read += 1;
                    }
                    Some(_) => return Err(Error::malformed("bfrange array needs strings")),
                }
            }
            if read != count {
                return Err(Error::malformed(
                    "bfrange array has fewer entries than its domain",
                ));
            }
        }
        _ => return Err(Error::malformed("bfrange needs a destination")),
    }
    Ok(())
}

/// Sort mappings by `(width, code)` and keep the last value for each key.
fn compact(mappings: &mut Vec<((u8, u32), Text)>) {
    if mappings.windows(2).all(|pair| pair[0].0 < pair[1].0) {
        return;
    }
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

#[inline]
fn insert(
    mappings: &mut Vec<((u8, u32), Text)>,
    width: u8,
    code: u32,
    text: Text,
    text_bytes: &mut usize,
) -> Result<()> {
    *text_bytes = (*text_bytes)
        .checked_add(text.len())
        .filter(|total| *total <= MAX_MAPPING_TEXT_BYTES)
        .ok_or(Error::TooMany {
            what: "a /ToUnicode map's text",
            limit: MAX_MAPPING_TEXT_BYTES,
        })?;
    let key = (width, code);
    if mappings.len() >= MAX_MAPPINGS as usize {
        compact(mappings);
        match mappings.binary_search_by_key(&key, |entry| entry.0) {
            Ok(index) => {
                mappings[index].1 = text;
                return Ok(());
            }
            Err(_) if mappings.len() >= MAX_MAPPINGS as usize => {
                return Err(Error::malformed("too many mappings"));
            }
            Err(_) => {}
        }
    }
    mappings.push((key, text));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_CODESPACE_RANGES, MAX_MAPPINGS, ToUnicode};
    use crate::document::Document;
    use crate::object::Object;
    use alloc::format;
    use alloc::string::String;

    const SIMPLE: &str = "\
/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
<< /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
2 beginbfchar
<0003> <0041>
<0004> <0044>
endbfchar
1 beginbfrange
<0010> <0012> [<0061> <0062> <0063>]
endbfrange
1 beginbfrange
<0020> <0022> <0078>
endbfrange
endcmap
";

    fn parse(text: &str) -> ToUnicode {
        ToUnicode::parse(text.as_bytes()).expect("parse")
    }

    #[test]
    fn bfchar_bfrange_and_arrays_map_known_codes() {
        let cmap = parse(SIMPLE);
        assert_eq!(cmap.code_lengths(), &[2]);
        assert_eq!(cmap.max_code_length(), 2);
        assert_eq!(cmap.text(0x0003, 2), Some("A"));
        assert_eq!(cmap.text(0x0004, 2), Some("D"));
        // The array destination is taken entry by entry.
        assert_eq!(cmap.text(0x0010, 2), Some("a"));
        assert_eq!(cmap.text(0x0011, 2), Some("b"));
        assert_eq!(cmap.text(0x0012, 2), Some("c"));
        // A single destination increments its last byte.
        assert_eq!(cmap.text(0x0020, 2), Some("x"));
        assert_eq!(cmap.text(0x0021, 2), Some("y"));
        assert_eq!(cmap.text(0x0022, 2), Some("z"));
        assert_eq!(cmap.text(0x0023, 2), None);
        assert_eq!(cmap.text(0x0003, 1), None, "the width is part of the key");
        assert_eq!(cmap.len(), 8);
    }

    #[test]
    fn hex_strings_need_no_separator_and_may_hold_whitespace() {
        let cmap = parse(
            "1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
             2 beginbfchar <0001><0070> <00 02> <0041> endbfchar",
        );
        assert_eq!(cmap.text(0x0001, 2), Some("p"));
        assert_eq!(cmap.text(0x0002, 2), Some("A"));
    }

    #[test]
    fn comments_dictionaries_and_odd_widths_are_read() {
        let cmap = parse(
            "% a comment <DEAD> that maps nothing\n\
             1 begincodespacerange <00> <FF> endcodespacerange\n\
             1 beginbfchar <41> <41> endbfchar",
        );
        assert_eq!(cmap.code_lengths(), &[1]);
        assert_eq!(cmap.text(0x41, 1), Some("A"), "a one-byte destination");
    }

    #[test]
    fn comments_end_at_a_carriage_return() {
        // A PostScript end-of-line marker may be CR, LF or CRLF; a comment
        // terminated by a bare CR must not swallow the mapping on the next line.
        let cmap = parse(
            "% mapping follows\r1 begincodespacerange <00> <FF> endcodespacerange\n\
             % another comment\r1 beginbfchar <41> <58> endbfchar\n",
        );
        assert_eq!(cmap.text(0x41, 1), Some("X"));
    }

    #[test]
    fn a_range_longer_than_a_byte_carries_instead_of_repeating() {
        // 0x0041 + 0x101 would wrap a single byte; the carry is what writers mean.
        let cmap = parse(
            "1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
             1 beginbfrange <0000> <0101> <0041> endbfrange",
        );
        assert_eq!(cmap.text(0x0100, 2), Some("\u{141}"));
    }

    #[test]
    fn a_four_byte_code_is_allowed_and_five_is_not() {
        let four = parse(
            "1 begincodespacerange <00000000> <FFFFFFFF> endcodespacerange\n\
             1 beginbfchar <00000041> <0041> endbfchar",
        );
        assert_eq!(four.max_code_length(), 4);
        assert_eq!(four.text(0x41, 4), Some("A"));

        assert!(
            ToUnicode::parse(b"1 begincodespacerange <0000000000> <FFFFFFFFFF> endcodespacerange")
                .is_err(),
            "a five-byte code is out of range"
        );
    }

    #[test]
    fn malformed_cmaps_are_errors_not_panics() {
        let cases: &[&[u8]] = &[
            b"1 begincodespacerange <0000> <FFFF>",
            b"1 begincodespacerange <0000> <FFFFFF> endcodespacerange",
            b"1 begincodespacerange <> <> endcodespacerange",
            b"1 beginbfchar <0001> <0041>",
            b"1 beginbfchar <0001>",
            b"1 beginbfchar <0001> <00> endbfchar",
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0012> <0010> <0041> endbfrange",
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0010> <0012> [<0061>] endbfrange",
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0010> <0011> [<0061> <0062> <0063>] endbfrange",
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0010> <0012> <0041",
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0000> <00FFFFFF> <0041> endbfrange",
            b"no codespace at all",
            b"1 begincodespacerange <0000> <FFF> endcodespacerange",
            b"1 beginbfchar <0G01> <0041> endbfchar",
        ];
        for case in cases {
            assert!(
                ToUnicode::parse(case).is_err(),
                "should not parse: {}",
                String::from_utf8_lossy(case)
            );
        }
    }

    #[test]
    fn the_bounds_refuse_growth_before_expanding_it() {
        let allowed = parse(
            "1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
             1 beginbfrange <0000> <FFFF> <00000041> endbfrange",
        );
        assert_eq!(allowed.len(), 65_536);

        let over = format!(
            "1 begincodespacerange <0000> <7FFFFF> endcodespacerange\n\
             1 beginbfrange <00000000> <{:X}> <0041> endbfrange",
            MAX_MAPPINGS + 1
        );
        assert!(
            ToUnicode::parse(over.as_bytes()).is_err(),
            "more than {MAX_MAPPINGS} mappings is refused"
        );

        let mut ranges = String::new();
        for _ in 0..=MAX_CODESPACE_RANGES {
            ranges.push_str("<0000> <FFFF> ");
        }
        let text = format!(
            "1 begincodespacerange {} endcodespacerange",
            ranges.trim_end()
        );
        assert!(
            ToUnicode::parse(text.as_bytes()).is_err(),
            "more than {MAX_CODESPACE_RANGES} code space ranges is refused"
        );
    }

    #[test]
    fn the_predefined_cmap_reads_shift_jis() {
        // Both spellings, because a writer's capital letters must not cost a page
        // its text: `90MS-RKSJ-H` is legal and common.
        let map = super::Predefined::by_name(b"90ms-RKSJ-H").expect("shipped");
        let upper = super::Predefined::by_name(b"90MS-RKSJ-H").expect("case-insensitive");
        assert_eq!(upper.text(0x93FA, 2), map.text(0x93FA, 2));
        assert_eq!(map.code_lengths(), &[1, 2]);
        assert_eq!(map.max_code_length(), 2);
        // `Hello` in single-byte codes, then the fixture's own text.
        assert_eq!(map.text(0x48, 1), Some('H'));
        assert_eq!(map.text(0x93FA, 2), Some('\u{65E5}'), "日, not the radical");
        assert_eq!(map.text(0x967B, 2), Some('\u{672C}'));
        assert_eq!(map.text(0x8CEA, 2), Some('\u{8A9E}'));
        assert_eq!(map.text(0x8365, 2), Some('\u{30C6}'));
        assert_eq!(map.text(0xFFFF, 2), None, "unmapped code");
        assert_eq!(map.text(0x93FA, 1), None, "the width is part of the key");
        // An `/Encoding` name this build does not ship is unknown, not guessed.
        // (`90pv-RKSJ-H` was this assertion's subject until batch 4 shipped it.)
        assert!(super::Predefined::by_name(b"91pv-RKSJ-H").is_none());

        // The second family: a Unicode CMap, where a code stands for itself.
        let unicode = super::Predefined::by_name(b"UniJIS-UCS2-H").expect("shipped");
        assert_eq!(
            unicode.text(0x65E5, 2),
            Some('日'),
            "the code is the character"
        );
        // `UniJIS-UCS2-H` covers ASCII as two-byte UCS-2 codes.
        assert_eq!(unicode.text(0x0041, 2), Some('A'));
        assert_eq!(
            unicode.text(0x65E5, 1),
            None,
            "UCS-2 codes are two bytes wide"
        );
        assert!(
            unicode.text(0xE000, 2).is_none(),
            "a code the CMap does not cover is not invented"
        );
    }

    #[test]
    fn the_fixtures_cmap_parses_through_the_document() {
        let path = format!(
            "{}/tests/fixtures/tounicode.pdf",
            env!("CARGO_MANIFEST_DIR")
        );
        let document = Document::open_path(&path).expect("open fixture");
        let page = document.page(0).expect("page");
        let resources = page.resources.expect("resources");
        let fonts = document
            .resolve(resources.get(b"Font"))
            .expect("resolve fonts")
            .expect("fonts");
        let Object::Dictionary(fonts) = fonts else {
            panic!("fonts is not a dictionary");
        };
        let font = fonts.get(b"F1").expect("F1");
        let font = document
            .resolve(Some(font))
            .expect("resolve font")
            .expect("font");
        let Object::Dictionary(font) = font else {
            panic!("font is not a dictionary");
        };
        let Object::Reference(id) = font.get(b"ToUnicode").expect("/ToUnicode") else {
            panic!("/ToUnicode is not a reference");
        };
        let data = document.stream_data(*id).expect("cmap stream");
        let cmap = ToUnicode::parse(&data).expect("parse the fixture's CMap");
        assert_eq!(cmap.code_lengths(), &[2]);
        assert_eq!(cmap.text(0x0003, 2), Some("A"));
        assert_eq!(cmap.text(0x0004, 2), Some("D"));
        assert_eq!(cmap.text(0x0010, 2), Some("a"));
        assert_eq!(cmap.text(0x0011, 2), Some("b"));
        assert_eq!(cmap.text(0x0012, 2), Some("c"));
        assert_eq!(cmap.text(0x0020, 2), Some("x"));
        assert_eq!(cmap.text(0x0022, 2), Some("z"));
    }
}
