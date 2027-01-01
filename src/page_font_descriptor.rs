//! Page font `/FontDescriptor` details (§7.8.1 Table 122).
//!
//! [`Document::page_font_descriptors`] lists the `/FontDescriptor` entries of a
//! page's font resources in `/Resources /Font` order, and
//! [`Document::page_font_descriptor`] reads the descriptor of one named font
//! resource. A simple font's own `/FontDescriptor` is read first; a composite
//! (`Type0`) font without one is followed through `/DescendantFonts` to its
//! first descendant that carries a descriptor. Fonts without a descriptor
//! dictionary are skipped.
//!
//! Readers are bounded like the rest of the crate: indirect reference chains
//! are followed to at most 16 hops with cycle detection, resource and
//! descriptor dictionaries are capped at 4096 entries, names and strings at
//! 4096 bytes, `/FontBBox` must hold four numbers and `/Panose` ten bytes.
//! Absent or null entries are reported as `None`; a wrong-typed value, an
//! unknown `/Type` or `/FontStretch` name, or an out-of-shape array is refused
//! with [`Error::Malformed`], and over-cap values with [`Error::TooMany`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page_inventory::{name_text, resolve};

mod read;

/// `/Flags` bit field of a font descriptor (§7.8.1 Table 121).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FontDescriptorFlags {
    /// Raw `/Flags` integer value, including any reserved bits.
    pub raw: i64,
    /// Bit 1: all glyphs have the same width (fixed pitch).
    pub fixed_pitch: bool,
    /// Bit 2: glyphs have serifs.
    pub serif: bool,
    /// Bit 3: symbolic font using a custom character set.
    pub symbolic: bool,
    /// Bit 4: glyphs are cursive or script.
    pub script: bool,
    /// Bit 6: nonsymbolic font using the standard Latin encoding.
    pub nonsymbolic: bool,
    /// Bit 7: glyphs are italic.
    pub italic: bool,
    /// Bit 17: glyphs have cap-height metrics.
    pub all_cap: bool,
    /// Bit 18: glyphs are small capitals.
    pub small_cap: bool,
    /// Bit 19: glyphs are bold with thick strokes and no serifs.
    pub force_bold: bool,
}

impl FontDescriptorFlags {
    /// Decode a raw `/Flags` integer into its named bits.
    pub fn from_bits(raw: i64) -> Self {
        Self {
            raw,
            fixed_pitch: raw & 1 != 0,
            serif: raw & 2 != 0,
            symbolic: raw & 4 != 0,
            script: raw & 8 != 0,
            nonsymbolic: raw & 32 != 0,
            italic: raw & 64 != 0,
            all_cap: raw & 65_536 != 0,
            small_cap: raw & 131_072 != 0,
            force_bold: raw & 262_144 != 0,
        }
    }
}

/// A font descriptor's `/Style` dictionary (§7.8.1 Table 122).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontDescriptorStyle {
    /// `/Panose` ten classification bytes, each in `0..=255`.
    pub panose: Option<[u8; 10]>,
}

/// One page font's `/FontDescriptor` details (§7.8.1 Table 122).
#[derive(Debug, Clone, PartialEq)]
pub struct FontDescriptorDetail {
    /// Font resource name in `/Resources /Font`.
    pub name: String,
    /// The font dictionary's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// The `/FontDescriptor` dictionary's indirect object id, when the entry
    /// is a reference.
    pub descriptor_object: Option<ObjectId>,
    /// Index in the font's `/DescendantFonts` array whose descriptor supplied
    /// these details; `None` when the font's own `/FontDescriptor` was used.
    pub descendant: Option<usize>,
    /// `/Type`, normally `FontDescriptor`.
    pub descriptor_type: Option<String>,
    /// `/FontName`.
    pub font_name: Option<String>,
    /// `/FontFamily`.
    pub font_family: Option<String>,
    /// `/FontStretch`: `UltraCondensed`, `ExtraCondensed`, `Condensed`,
    /// `SemiCondensed`, `Normal`, `SemiExpanded`, `Expanded`, `ExtraExpanded`
    /// or `UltraExpanded`.
    pub font_stretch: Option<String>,
    /// `/FontWeight` (typically 100 to 900).
    pub font_weight: Option<f64>,
    /// `/Flags` bits.
    pub flags: Option<FontDescriptorFlags>,
    /// `/FontBBox` glyph bounding box `[llx lly urx ury]`.
    pub font_bbox: Option<[f64; 4]>,
    /// `/ItalicAngle` in degrees, counter-clockwise from vertical.
    pub italic_angle: Option<f64>,
    /// `/Ascent` in glyph space.
    pub ascent: Option<f64>,
    /// `/Descent` in glyph space.
    pub descent: Option<f64>,
    /// `/Leading` in glyph space.
    pub leading: Option<f64>,
    /// `/CapHeight` in glyph space.
    pub cap_height: Option<f64>,
    /// `/XHeight` in glyph space.
    pub x_height: Option<f64>,
    /// `/StemV` vertical stem width.
    pub stem_v: Option<f64>,
    /// `/StemH` horizontal stem width.
    pub stem_h: Option<f64>,
    /// `/AvgWidth` average glyph width.
    pub avg_width: Option<f64>,
    /// `/MaxWidth` maximum glyph width.
    pub max_width: Option<f64>,
    /// `/MissingWidth` width of glyphs absent from `/Widths`.
    pub missing_width: Option<f64>,
    /// `/FontFile` embedded Type 1 font program stream object id.
    pub font_file: Option<ObjectId>,
    /// `/FontFile2` embedded TrueType font program stream object id.
    pub font_file2: Option<ObjectId>,
    /// `/FontFile3` embedded OpenType or CFF font program stream object id.
    pub font_file3: Option<ObjectId>,
    /// `/CharSet` character names.
    pub char_set: Option<String>,
    /// `/Style` dictionary.
    pub style: Option<FontDescriptorStyle>,
}

impl Document {
    /// Read the `/FontDescriptor` details of every font used by page `index`
    /// (§7.8.1 Table 122).
    ///
    /// Entries are returned in the page's effective `/Resources /Font`
    /// dictionary order. A simple font's own `/FontDescriptor` is read; for a
    /// composite font without one, `/DescendantFonts` is scanned in array order
    /// for the first descendant with a `/FontDescriptor`, whose array index is
    /// reported in [`FontDescriptorDetail::descendant`]. Fonts without a
    /// descriptor dictionary and null font entries are skipped.
    ///
    /// `/Type` must be the name `FontDescriptor` when present, `/FontStretch`
    /// one of the nine standard names, `/Flags` an integer, numeric entries
    /// finite numbers, `/FontBBox` four finite numbers and `/Panose` ten
    /// integers in `0..=255`. `/FontFile*` entries must be indirect references
    /// to streams. Absent or null entries are reported as `None`.
    ///
    /// An absent `/Font` resource dictionary returns an empty list; a
    /// non-dictionary `/Resources /Font`, a font entry that is not a
    /// dictionary, a `/FontDescriptor` entry that is not a dictionary, more
    /// than 4096 resources, descendants, descriptor or style entries, an
    /// over-long name or string, a cyclic or over-deep indirect reference, a
    /// malformed descriptor field and an out-of-range page index are refused.
    pub fn page_font_descriptors(&self, index: usize) -> Result<Vec<FontDescriptorDetail>> {
        self.with_page(index, |page| {
            let Some(fonts) = read::page_font_dictionary(self, page)? else {
                return Ok(Vec::new());
            };
            let mut details = Vec::new();
            for (name, value) in fonts.entries() {
                let object = value.as_reference();
                let dict = match resolve(self, value)? {
                    Object::Dictionary(dict) => dict,
                    Object::Null => continue,
                    _ => {
                        return Err(Error::malformed(
                            "a page /Resources /Font entry that is not a dictionary",
                        ));
                    }
                };
                if let Some(detail) =
                    read::descriptor_detail(self, name_text(name)?, object, &dict)?
                {
                    details.push(detail);
                }
            }
            Ok(details)
        })
    }

    /// Read the `/FontDescriptor` details of one named page font resource
    /// (§7.8.1 Table 122).
    ///
    /// `resource_name` is the name in the page's effective `/Resources /Font`
    /// (for example `F1`, without the leading slash). A simple font's own
    /// descriptor is read; a composite font without one is followed through
    /// `/DescendantFonts` in array order to its first descendant with a
    /// descriptor. The same entry, name, reference and entry-count bounds as
    /// [`Document::page_font_descriptors`] apply.
    ///
    /// Returns `None` when the page has no `/Font` resources, the name is
    /// absent or null, the font entry is null, or the font and its descendants
    /// have no descriptor dictionary. A non-dictionary `/Resources /Font` or
    /// entry, a non-dictionary `/FontDescriptor` entry, a malformed descriptor
    /// field and an out-of-range page index are refused.
    pub fn page_font_descriptor(
        &self,
        index: usize,
        resource_name: &str,
    ) -> Result<Option<FontDescriptorDetail>> {
        self.with_page(index, |page| {
            let Some(fonts) = read::page_font_dictionary(self, page)? else {
                return Ok(None);
            };
            let Some((name, value)) = fonts
                .iter()
                .find(|(name, _)| *name == resource_name.as_bytes())
            else {
                return Ok(None);
            };
            let object = value.as_reference();
            let dict = match resolve(self, value)? {
                Object::Dictionary(dict) => dict,
                Object::Null => return Ok(None),
                _ => {
                    return Err(Error::malformed(
                        "a page /Resources /Font entry that is not a dictionary",
                    ));
                }
            };
            read::descriptor_detail(self, name_text(name)?, object, &dict)
        })
    }
}
