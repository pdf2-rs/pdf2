//! Embedded font program containers: OpenType (CFF or TrueType outlines),
//! bare CFF (`/Type1C`, `/CIDFontType0C`) and TrueType (`/FontFile2`).
//!
//! `/FontFile3` with `/Subtype /OpenType` may carry either a CFF table
//! (`OTTO`) or TrueType `glyf` outlines (`0x00010000` / `true`). `Font::cff`
//! reads the first and `Font::true_type` the second; this dispatcher picks by
//! the sfnt signature so an OpenType TrueType program is not refused as CFF.

use pdf2::Encoding;

use crate::font::Font;

/// Parse any embedded OpenType, TrueType or bare CFF program.
pub(crate) fn open_type(encoding: Encoding, data: Vec<u8>, symbolic: bool) -> Option<Font> {
    if data.starts_with(b"OTTO") {
        return Font::cff(encoding, data);
    }
    if data.starts_with(&[0, 1, 0, 0]) || data.starts_with(b"true") {
        return Font::true_type_with_symbolic(encoding, data, symbolic);
    }
    Font::cff(encoding, data)
}
