//! Conservative Type0 text recovery when a font has no `/ToUnicode` CMap.
//!
//! A CID is meaningful only through data: its Adobe ordering's Unicode CMap,
//! or an embedded sfnt's Unicode `cmap`/glyph names reached through
//! `/CIDToGIDMap`. Ambiguous reverse mappings and malformed font data yield no
//! character rather than a guessed one.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::content_cid::first_descendant;
use crate::cmap::Predefined;
use crate::document::Document;
use crate::encoding::glyph_name_character;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use read_fonts::tables::cmap::{CmapIterLimits, CmapSubtable, PlatformId};
use read_fonts::types::GlyphId;
use read_fonts::{FontRef, TableProvider};
use skrifa::MetadataProvider;

/// Most Unicode `cmap` entries inspected while inverting one embedded font.
/// Exceeding this invalidates that font source: a partial reverse map could
/// miss a later, conflicting Unicode mapping and would no longer be conservative.
const MAX_REVERSE_CMAP_ENTRIES: usize = 1_200_000;

/// Text recovered for CIDs, with the ordering's standard mapping taking
/// precedence over glyph-level evidence for the same CID.
#[derive(Debug, Clone, Default)]
pub(super) struct RecoveredMap {
    ordering: Option<Predefined>,
    glyphs: BTreeMap<u32, char>,
}

impl RecoveredMap {
    /// The character this evidence assigns to `cid`, if it assigns one unambiguously.
    pub(super) fn text(&self, cid: u32) -> Option<char> {
        self.ordering
            .as_ref()
            .and_then(|map| map.code_text(cid))
            .or_else(|| self.glyphs.get(&cid).copied())
    }

    fn is_empty(&self) -> bool {
        self.ordering.is_none() && self.glyphs.is_empty()
    }
}

/// Recovery for an Identity-H/V font, retaining the established refusal name.
pub(super) fn identity(document: &Document, font: &Dictionary) -> Result<RecoveredMap> {
    require(
        document,
        font,
        "composite (Type0) fonts without a /ToUnicode map",
    )
}

/// Recovery for an embedded encoding CMap, retaining its established refusal name.
pub(super) fn embedded(document: &Document, font: &Dictionary) -> Result<RecoveredMap> {
    require(
        document,
        font,
        "embedded CMap-encoded composite (Type0) fonts",
    )
}

fn require(document: &Document, font: &Dictionary, what: &'static str) -> Result<RecoveredMap> {
    recover(document, font)
        .filter(|map| !map.is_empty())
        .ok_or(Error::Unsupported { what })
}

fn recover(document: &Document, font: &Dictionary) -> Option<RecoveredMap> {
    let descendant = first_descendant(document, font).ok()??;
    Some(RecoveredMap {
        ordering: ordering_map(document, &descendant),
        glyphs: embedded_glyphs(document, &descendant).unwrap_or_default(),
    })
}

/// The shipped Unicode CMap for an Adobe CID ordering. `Identity` deliberately
/// has no such map: its CIDs have no character meaning without the font program.
fn ordering_map(document: &Document, descendant: &Dictionary) -> Option<Predefined> {
    let info = document
        .resolve_shallow(descendant.get(b"CIDSystemInfo"))
        .ok()??;
    let Object::Dictionary(info) = info else {
        return None;
    };
    let registry = document.resolve_shallow(info.get(b"Registry")).ok()??;
    let ordering = document.resolve_shallow(info.get(b"Ordering")).ok()??;
    let (Object::String(registry), Object::String(ordering)) = (registry, ordering) else {
        return None;
    };
    if registry.as_bytes() != b"Adobe" {
        return None;
    }
    match ordering.as_bytes() {
        b"Japan1" => Some(Predefined::from_generated(include_bytes!(
            "../data/japan1_unijis_ucs2_cid.bin"
        ))),
        #[cfg(feature = "gbk-core")]
        b"GB1" => Some(Predefined::from_generated(include_bytes!(
            "../data/gb1_unigb_ucs2_cid.bin"
        ))),
        #[cfg(feature = "cns")]
        b"CNS1" => Some(Predefined::from_generated(include_bytes!(
            "../data/cns1_unicns_ucs2_cid.bin"
        ))),
        #[cfg(feature = "korean")]
        b"Korea1" => Some(Predefined::from_generated(include_bytes!(
            "../data/korea1_uniks_ucs2_cid.bin"
        ))),
        _ => None,
    }
}

#[derive(Debug)]
enum CidToGid {
    Identity,
    Table(Vec<u16>),
}

/// Recover CID → character through the descendant's embedded sfnt. Bare CFF
/// needs a container and CID-keyed CFF charset inversion; neither is guessed here.
fn embedded_glyphs(document: &Document, descendant: &Dictionary) -> Option<BTreeMap<u32, char>> {
    let descriptor = document
        .resolve_shallow(descendant.get(b"FontDescriptor"))
        .ok()??;
    let Object::Dictionary(descriptor) = descriptor else {
        return None;
    };
    let data = [b"FontFile2".as_slice(), b"FontFile3".as_slice()]
        .into_iter()
        .find_map(|key| stream_data(document, descriptor.get(key)))?;
    let face = FontRef::from_index(&data, 0).ok()?;
    let characters = glyph_characters(&face)?;
    let to_gid = cid_to_gid(document, descendant)?;
    let mut recovered = BTreeMap::new();
    match to_gid {
        CidToGid::Identity => {
            for (gid, character) in characters {
                if let Some(character) = character {
                    recovered.insert(u32::from(gid), character);
                }
            }
        }
        CidToGid::Table(table) => {
            for (cid, gid) in table.into_iter().enumerate() {
                if let Some(Some(character)) = characters.get(&gid) {
                    recovered.insert(u32::try_from(cid).unwrap_or(u32::MAX), *character);
                }
            }
        }
    }
    Some(recovered)
}

fn stream_data(document: &Document, value: Option<&Object>) -> Option<Vec<u8>> {
    match value? {
        Object::Reference(id) => document.stream_data(*id).ok(),
        Object::Stream(stream) => document.decode_stream(stream).ok(),
        _ => None,
    }
}

fn cid_to_gid(document: &Document, descendant: &Dictionary) -> Option<CidToGid> {
    match descendant.get(b"CIDToGIDMap") {
        None => Some(CidToGid::Identity),
        Some(Object::Name(name)) if name == b"Identity" => Some(CidToGid::Identity),
        Some(Object::Reference(id)) => table(document.stream_data(*id).ok()?),
        Some(Object::Stream(stream)) => table(document.decode_stream(stream).ok()?),
        _ => None,
    }
}

fn table(data: Vec<u8>) -> Option<CidToGid> {
    if !data.len().is_multiple_of(2) {
        return None;
    }
    Some(CidToGid::Table(
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect(),
    ))
}

/// Invert every Unicode subtable and add PostScript/CFF glyph names. `None` in
/// the value records a conflict, so a glyph with two possible characters is
/// omitted instead of selecting whichever mapping happened to be visited first.
fn glyph_characters(face: &FontRef<'_>) -> Option<BTreeMap<u16, Option<char>>> {
    let mut glyphs = BTreeMap::new();
    let mut visited = 0_usize;
    if let Ok(cmap) = face.cmap() {
        let limits = CmapIterLimits::default_for_font(face);
        for record in cmap.encoding_records() {
            let Ok(subtable) = record.subtable(cmap.offset_data()) else {
                continue;
            };
            if !is_unicode_cmap(record.platform_id(), record.encoding_id(), &subtable) {
                continue;
            }
            if let CmapSubtable::Format2(table) = &subtable {
                // Read-fonts maps format 2 but does not iterate it. Its codes
                // are 16-bit, so exhaust that space with the renderer's reader.
                for code in 0..=u32::from(u16::MAX) {
                    let gid =
                        cmap_format2_glyph(table.offset_data().as_bytes(), code).map(GlyphId::from);
                    if !visit_codepoint(&mut glyphs, &mut visited, code, gid) {
                        return None;
                    }
                }
                continue;
            }
            for (code, gid) in subtable.iter_with_limits(limits) {
                if !visit_codepoint(&mut glyphs, &mut visited, code, Some(gid)) {
                    return None;
                }
            }
        }
    }
    for (gid, name) in face.glyph_names().iter() {
        if name.is_synthesized() {
            continue;
        }
        let Ok(gid) = u16::try_from(gid.to_u32()) else {
            continue;
        };
        let Some(character) = glyph_name_character(name.as_str().as_bytes()) else {
            continue;
        };
        insert_character(&mut glyphs, gid, character);
    }
    Some(glyphs)
}

/// Unicode record selection matches the renderer's maintained cmap compatibility.
fn is_unicode_cmap(platform: PlatformId, encoding: u16, subtable: &CmapSubtable<'_>) -> bool {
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

/// Count one inspected pair and add its unambiguous character. Format 2 uses
/// this for candidates too, bounding work even when most candidates are unmapped.
fn visit_codepoint(
    glyphs: &mut BTreeMap<u16, Option<char>>,
    visited: &mut usize,
    code: u32,
    gid: Option<GlyphId>,
) -> bool {
    *visited += 1;
    if *visited > MAX_REVERSE_CMAP_ENTRIES {
        return false;
    }
    let Some(character) = core::char::from_u32(code) else {
        return true;
    };
    let Some(gid) = gid else {
        return true;
    };
    let Ok(gid) = u16::try_from(gid.to_u32()) else {
        return true;
    };
    if gid != 0 {
        insert_character(glyphs, gid, character);
    }
    true
}

/// Map a high-byte-through-table (format 2) cmap codepoint, matching the renderer.
fn cmap_format2_glyph(data: &[u8], codepoint: u32) -> Option<u16> {
    let codepoint = u16::try_from(codepoint).ok()?;
    let read = |at: usize| -> Option<[u8; 2]> { Some([*data.get(at)?, *data.get(at + 1)?]) };
    let unsigned = |at: usize| read(at).map(u16::from_be_bytes);
    let high = usize::from(codepoint >> 8);
    let low = codepoint & 0x00ff;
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

fn insert_character(glyphs: &mut BTreeMap<u16, Option<char>>, gid: u16, character: char) {
    match glyphs.get_mut(&gid) {
        Some(mapped) => {
            if *mapped != Some(character) {
                *mapped = None;
            }
        }
        None => {
            glyphs.insert(gid, Some(character));
        }
    }
}
