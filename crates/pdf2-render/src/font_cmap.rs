//! Character-map compatibility for the renderer's simple-font lookup.

use read_fonts::tables::cmap::{CmapSubtable, PlatformId};

/// Whether a cmap record is Unicode-compatible in the same cases as the old
/// backend. In particular, Windows full-repertoire maps must use format 12 or
/// 13; a Windows symbol map is not a Unicode map for simple-font lookup.
pub(crate) fn is_unicode_cmap(
    platform: PlatformId,
    encoding: u16,
    subtable: &CmapSubtable<'_>,
) -> bool {
    match platform {
        PlatformId::Unicode => true,
        PlatformId::Windows if encoding == 1 => true,
        PlatformId::Windows => {
            encoding == 10
                && matches!(
                    subtable,
                    CmapSubtable::Format12(_) | CmapSubtable::Format13(_)
                )
        }
        _ => false,
    }
}

/// Whether a cmap record is a Windows symbolic `(3,0)` map. Symbol lookup is
/// deliberately separate from Unicode lookup: its codes may need the `0xF000`
/// bias, and descriptor `/Flags` decides whether it takes precedence.
pub(crate) fn is_symbol_cmap(platform: PlatformId, encoding: u16) -> bool {
    matches!(platform, PlatformId::Windows) && encoding == 0
}

/// Read-fonts uses a 32-bit glyph id; PDF's simple-font path uses 16-bit IDs.
fn cmap_glyph(id: read_fonts::types::GlyphId) -> Option<u16> {
    u16::try_from(id.to_u32()).ok()
}

/// Map one subtable with the old backend's format-specific .notdef behavior.
/// Read-fonts does not currently dispatch format 2, so that format is read here.
pub(crate) fn map_cmap_subtable(subtable: &CmapSubtable<'_>, codepoint: u32) -> Option<u16> {
    match subtable {
        CmapSubtable::Format0(table) => table
            .map_codepoint(codepoint)
            .and_then(cmap_glyph)
            .filter(|id| *id != 0),
        CmapSubtable::Format2(table) => {
            cmap_format2_glyph(table.offset_data().as_bytes(), codepoint)
        }
        _ => subtable.map_codepoint(codepoint).and_then(cmap_glyph),
    }
}

/// Map a high-byte-through-table (format 2) cmap codepoint.
fn cmap_format2_glyph(data: &[u8], codepoint: u32) -> Option<u16> {
    let codepoint = u16::try_from(codepoint).ok()?;
    let read = |at: usize| -> Option<[u8; 2]> { Some([*data.get(at)?, *data.get(at + 1)?]) };
    let unsigned = |at: usize| read(at).map(u16::from_be_bytes);
    let high = usize::from(codepoint >> 8);
    let low = codepoint & 0x00ff;
    // SubHeader 0 is special for single-byte codes below 0xff.
    let index = if codepoint < 0xff {
        0
    } else {
        usize::from(unsigned(6 + high * 2)? / 8)
    };
    let header = 518_usize.checked_add(index.checked_mul(8)?)?;
    let first = unsigned(header)?;
    let count = unsigned(header + 2)?;
    let delta = read(header + 4).map(i16::from_be_bytes)?;
    let range_offset = unsigned(header + 6)?;
    let end = first.checked_add(count)?;
    if low < first || low >= end {
        return None;
    }
    let glyph_at = header
        .checked_add(6)?
        .checked_add(usize::from(range_offset))?
        .checked_add(usize::from(low.checked_sub(first)?) * 2)?;
    let glyph = unsigned(glyph_at)?;
    if glyph == 0 {
        return None;
    }
    u16::try_from((i32::from(glyph) + i32::from(delta)) % 65_536).ok()
}

#[cfg(test)]
mod tests {
    use super::cmap_format2_glyph;

    #[test]
    fn format2_cmaps_map_single_and_double_byte_codes() {
        let mut data = vec![0_u8; 538];
        data[0..2].copy_from_slice(&2_u16.to_be_bytes());
        data[2..4].copy_from_slice(&538_u16.to_be_bytes());
        // High byte 1 selects SubHeader 1 (byte offset 1 * 8).
        data[8..10].copy_from_slice(&8_u16.to_be_bytes());
        // SubHeader 0: one single-byte code, glyph 7 at byte 534.
        data[518..520].copy_from_slice(&65_u16.to_be_bytes());
        data[520..522].copy_from_slice(&1_u16.to_be_bytes());
        data[524..526].copy_from_slice(&10_u16.to_be_bytes());
        // SubHeader 1: one double-byte code, glyph 7 + delta 1 at byte 536.
        data[526..528].copy_from_slice(&65_u16.to_be_bytes());
        data[528..530].copy_from_slice(&1_u16.to_be_bytes());
        data[530..532].copy_from_slice(&1_i16.to_be_bytes());
        data[532..534].copy_from_slice(&4_u16.to_be_bytes());
        data[534..536].copy_from_slice(&7_u16.to_be_bytes());
        data[536..538].copy_from_slice(&7_u16.to_be_bytes());
        assert_eq!(cmap_format2_glyph(&data, 0x41), Some(7));
        assert_eq!(cmap_format2_glyph(&data, 0x0141), Some(8));
        assert_eq!(cmap_format2_glyph(&data, 0x42), None);
        assert_eq!(cmap_format2_glyph(&data, 0x10000), None);
    }
}
