//! PDF Type 3 fonts built from the bundled bitmap glyphs.
//!
//! A Type 3 font carries each glyph as a content stream, so authoring
//! arbitrary Unicode needs no embedded TrueType subsetter and no new font
//! parser: the bitmap for each used character becomes a small vector path in
//! a CharProc, with a `/ToUnicode` map for extraction. Codes are one byte, so
//! more than 255 distinct glyphs are split across additional fonts.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::error::Result;
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};

use super::glyphs::{EM_UNITS, advance_units, draw_glyph, glyph_or_replacement};
use super::shape::{Cluster, ShapedGlyph, is_zero_width, shape_line};

/// Maximum glyph codes in one simple (Type 3) font's byte space.
const CODES_PER_FONT: usize = 255;

/// Appends a generated object to either a document edit or a new builder.
pub(crate) trait GlyphSink {
    fn add_glyph_object(&mut self, object: Object) -> Result<ObjectId>;
    /// Add the built-in Helvetica WinAnsi face if it is not already present.
    fn ensure_helvetica(&mut self) -> Result<ObjectId>;
}

impl GlyphSink for crate::edit::MutableDocument {
    fn add_glyph_object(&mut self, object: Object) -> Result<ObjectId> {
        self.try_add_object(object)
    }

    fn ensure_helvetica(&mut self) -> Result<ObjectId> {
        self.try_add_object(Object::Dictionary(super::text_page::helvetica_font()))
    }
}

impl GlyphSink for crate::writer::DocumentBuilder {
    fn add_glyph_object(&mut self, object: Object) -> Result<ObjectId> {
        let number = self.add_object(object);
        Ok(ObjectId::new(number, 0))
    }

    fn ensure_helvetica(&mut self) -> Result<ObjectId> {
        Ok(ObjectId::new(self.ensure_font(), 0))
    }
}

/// One glyph's drawing identity: the code point whose bitmap is drawn, and the
/// Unicode character it represents for `/ToUnicode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct GlyphKey {
    pub(crate) glyph: char,
    pub(crate) source: char,
}

/// The Type 3 fonts and code assignments for one generated appearance or page.
#[derive(Debug, Default)]
pub(crate) struct FontSet {
    fonts: Vec<Vec<u8>>,
    codes: BTreeMap<GlyphKey, (usize, u8)>,
    resources: Dictionary,
}

impl FontSet {
    /// Build fonts for every shaped glyph used by `texts`.
    pub(crate) fn build<S: GlyphSink>(sink: &mut S, texts: &[&str]) -> Result<Self> {
        let mut keys: Vec<GlyphKey> = Vec::new();
        for text in texts {
            for cluster in shape_line(text) {
                collect_cluster(&cluster, &mut keys);
            }
        }
        keys.sort_unstable();
        keys.dedup();
        if keys.is_empty() {
            return Ok(Self::default());
        }
        let mut fonts = Vec::new();
        let mut resources_fonts = Dictionary::new();
        let mut codes = BTreeMap::new();
        for (chunk_index, chunk) in keys.chunks(CODES_PER_FONT).enumerate() {
            let font_name = format!("Pdf2Uni{chunk_index}");
            let font_ref = build_font(sink, chunk, &font_name, chunk_index, &mut codes)?;
            resources_fonts.insert(font_name.as_bytes().to_vec(), Object::Reference(font_ref));
            fonts.push(font_name.into_bytes());
        }
        let mut resources = Dictionary::new();
        resources.insert("Font", Object::Dictionary(resources_fonts));
        Ok(Self {
            fonts,
            codes,
            resources,
        })
    }

    /// The `/Resources` dictionary holding the generated fonts.
    pub(crate) fn resources(&self) -> Dictionary {
        self.resources.clone()
    }

    /// The font resource name and single-byte code for one shaped glyph.
    pub(crate) fn lookup(&self, glyph: ShapedGlyph) -> Option<(&[u8], u8)> {
        let (font, code) = *self.codes.get(&GlyphKey {
            glyph: glyph.glyph,
            source: glyph.source,
        })?;
        Some((self.fonts.get(font)?.as_slice(), code))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }
}

fn collect_cluster(cluster: &Cluster, keys: &mut Vec<GlyphKey>) {
    keys.push(GlyphKey {
        glyph: cluster.base.glyph,
        source: cluster.base.source,
    });
    for mark in &cluster.marks {
        keys.push(GlyphKey {
            glyph: mark.glyph,
            source: mark.source,
        });
    }
}

fn build_font<S: GlyphSink>(
    sink: &mut S,
    keys: &[GlyphKey],
    font_name: &str,
    font_index: usize,
    codes: &mut BTreeMap<GlyphKey, (usize, u8)>,
) -> Result<ObjectId> {
    let mut char_procs = Dictionary::new();
    let mut differences = Vec::with_capacity(keys.len() * 2);
    let mut widths = Vec::with_capacity(keys.len());
    let mut to_unicode = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Pdf2Uni-UCS def\n/CMapType 2 def\n/WMode 0 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n",
    );
    let mut pairs = Vec::with_capacity(keys.len());
    for (position, key) in keys.iter().enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        let code = (position + 1) as u8;
        codes.insert(*key, (font_index, code));
        let name = format!("g{code}");
        char_procs.insert(name.as_bytes().to_vec(), {
            let stream = char_proc(key);
            let id = sink.add_glyph_object(Object::Stream(stream))?;
            Object::Reference(id)
        });
        differences.push(Object::Integer(i64::from(code)));
        differences.push(Object::name(name));
        let glyph = glyph_or_replacement(key.glyph);
        let width = if is_zero_width(key.source) {
            0
        } else {
            glyph.map_or(0, advance_units)
        };
        widths.push(Object::Integer(width));
        pairs.push((code, key.source));
    }
    for chunk in pairs.chunks(100) {
        to_unicode.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (code, source) in chunk {
            to_unicode.push_str(&format!("<{code:02X}> <{}>\n", utf16_hex(*source)));
        }
        to_unicode.push_str("endbfchar\n");
    }
    to_unicode.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
    let to_unicode_id = sink.add_glyph_object(Object::Stream(Stream::new(
        Dictionary::new(),
        to_unicode.into_bytes(),
    )))?;
    let mut encoding = Dictionary::new();
    encoding.insert("Type", Object::name("Encoding"));
    encoding.insert("Differences", Object::Array(differences));
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type3"));
    font.insert("Name", Object::name(font_name));
    font.insert(
        "FontBBox",
        Object::array([
            Object::Real(-128.0),
            Object::Real(-256.0),
            Object::Real(1088.0),
            Object::Real(1024.0),
        ]),
    );
    let scale = 1.0 / EM_UNITS as f64;
    font.insert(
        "FontMatrix",
        Object::array([
            Object::Real(scale),
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(scale),
            Object::Real(0.0),
            Object::Real(0.0),
        ]),
    );
    font.insert("CharProcs", Object::Dictionary(char_procs));
    font.insert("Encoding", Object::Dictionary(encoding));
    font.insert("FirstChar", Object::Integer(1));
    #[allow(clippy::cast_possible_truncation)]
    font.insert("LastChar", Object::Integer(keys.len() as i64));
    font.insert("Widths", Object::Array(widths));
    font.insert("ToUnicode", Object::Reference(to_unicode_id));
    font.insert("Resources", Object::Dictionary(Dictionary::new()));
    sink.add_glyph_object(Object::Dictionary(font))
}

fn char_proc(key: &GlyphKey) -> Stream {
    let mut content = Vec::new();
    let glyph = glyph_or_replacement(key.glyph);
    let width = if is_zero_width(key.source) {
        0
    } else {
        glyph.map_or(0, advance_units)
    };
    content.extend_from_slice(format!("{width} 0 0 -128 1088 1024 d1\n").as_bytes());
    if let Some(glyph) = glyph {
        draw_glyph(glyph, &mut content);
    }
    Stream::new(Dictionary::new(), content)
}

fn utf16_hex(character: char) -> String {
    let mut units = [0_u16; 2];
    let mut out = String::new();
    for unit in character.encode_utf16(&mut units) {
        out.push_str(&format!("{unit:04X}"));
    }
    out
}

/// Append the text operators for one line at `(x, y)` in current user space.
///
/// The caller has already been told which fonts exist in `fonts`; colours are
/// inherited from the surrounding graphics state.
pub(crate) fn write_text_line(
    content: &mut Vec<u8>,
    fonts: &FontSet,
    text: &str,
    x: f64,
    y: f64,
    size: f64,
    actual_text: bool,
) {
    if fonts.is_empty() || text.is_empty() {
        return;
    }
    let clusters = shape_line(text);
    if clusters.is_empty() {
        return;
    }
    content.extend_from_slice(b"BT\n");
    if actual_text {
        content.extend_from_slice(b"/Span << /ActualText ");
        let mut string = PdfString::hex(Vec::new());
        string.set_text_value(text);
        Object::String(string).write_to(content);
        content.extend_from_slice(b" >> BDC\n");
    }
    let mut pen = 0_i64;
    for cluster in &clusters {
        let item_x = x + pen as f64 * size / EM_UNITS as f64;
        emit_item(content, fonts, cluster.base, item_x, y, size);
        for mark in &cluster.marks {
            emit_item(content, fonts, *mark, item_x, y, size);
        }
        pen += cluster.width();
    }
    if actual_text {
        content.extend_from_slice(b"EMC\n");
    }
    content.extend_from_slice(b"ET\n");
}

fn emit_item(
    content: &mut Vec<u8>,
    fonts: &FontSet,
    glyph: ShapedGlyph,
    x: f64,
    y: f64,
    size: f64,
) {
    let Some((font, code)) = fonts.lookup(glyph) else {
        return;
    };
    content.extend_from_slice(b"/");
    content.extend_from_slice(font);
    content.extend_from_slice(format!(" {size:.4} Tf\n").as_bytes());
    content.extend_from_slice(format!("1 0 0 1 {x:.4} {y:.4} Tm\n<{code:02X}> Tj\n").as_bytes());
}

#[cfg(test)]
mod tests {
    use super::utf16_hex;

    #[test]
    fn supplementary_tounicode_destinations_are_utf16_surrogate_pairs() {
        assert_eq!(utf16_hex('😀'), "D83DDE00");
        assert_eq!(utf16_hex('𠀀'), "D840DC00");
        assert_eq!(utf16_hex('𐐀'), "D801DC00");
    }
}
