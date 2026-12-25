//! Type0/Identity-H fonts for HarfRust-shaped glyph runs.
//!
//! CIDs are the TrueType glyph ids, so `/CIDToGIDMap /Identity` selects the
//! exact contextual or conjunct outline. The complete static Noto program is
//! embedded as FontFile2; no platform font or dynamic subsetter is involved.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use harfrust::Font;

use super::fonts::GlyphSink;
use super::run::{OpenTypeRun, OpenTypeScript};
use crate::error::Result;
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::writer_support::deflate;

/// The resource name and metrics needed to paint one OpenType script.
#[derive(Debug, Clone)]
pub(crate) struct OpenTypeFont {
    pub(crate) name: Vec<u8>,
    pub(crate) reference: ObjectId,
}

/// Embed one static TrueType font and its shaped-glyph Unicode/width maps.
pub(crate) fn build_font<S: GlyphSink>(
    sink: &mut S,
    script: OpenTypeScript,
    runs: &[&OpenTypeRun],
) -> Result<OpenTypeFont> {
    let font = Font::new(script.data(), 0).expect("bundled Noto font must parse");
    let upem = i32::from(font.units_per_em());
    let mut mappings = BTreeMap::new();
    let mut widths = BTreeMap::new();
    for run in runs {
        for (gid, source) in run.mappings() {
            mappings
                .entry(gid)
                .and_modify(|existing: &mut String| {
                    if existing.is_empty() && !source.is_empty() {
                        *existing = source.clone();
                    }
                })
                .or_insert(source);
        }
        for glyph in &run.glyphs {
            widths.entry(glyph.gid).or_insert(glyph.width);
        }
    }

    let mut program_dict = Dictionary::new();
    program_dict.insert("Length1", Object::Integer(script.data().len() as i64));
    program_dict.insert("Filter", Object::name("FlateDecode"));
    let program = sink.add_glyph_object(Object::Stream(Stream::new(
        program_dict,
        deflate(script.data()),
    )))?;
    let descriptor =
        sink.add_glyph_object(Object::Dictionary(descriptor(script, &font, upem, program)))?;
    let descendant = sink.add_glyph_object(Object::Dictionary(descendant(
        script, descriptor, upem, &widths,
    )))?;
    let to_unicode = sink.add_glyph_object(Object::Stream(Stream::new(
        Dictionary::new(),
        to_unicode(&mappings).into_bytes(),
    )))?;

    let mut font_dict = Dictionary::new();
    font_dict.insert("Type", Object::name("Font"));
    font_dict.insert("Subtype", Object::name("Type0"));
    font_dict.insert("BaseFont", Object::name(script.base_font()));
    font_dict.insert("Encoding", Object::name("Identity-H"));
    font_dict.insert(
        "DescendantFonts",
        Object::array([Object::Reference(descendant)]),
    );
    font_dict.insert("ToUnicode", Object::Reference(to_unicode));
    let reference = sink.add_glyph_object(Object::Dictionary(font_dict))?;
    Ok(OpenTypeFont {
        name: script.resource_name().as_bytes().to_vec(),
        reference,
    })
}

fn descriptor(script: OpenTypeScript, font: &Font, upem: i32, program: ObjectId) -> Dictionary {
    let metrics = font.metrics();
    let line = metrics.hhea_line.or(metrics.typo_line);
    let ascent = line.map_or(upem, |line| line.ascender.to_i32());
    let descent = line.map_or(0, |line| line.descender.to_i32());
    let cap_height = metrics.cap_height.map_or(ascent, |height| height.to_i32());
    let cap_height = if cap_height > 0 { cap_height } else { ascent };
    let bounds = metrics.bounds;
    let mut descriptor = Dictionary::new();
    descriptor.insert("Type", Object::name("FontDescriptor"));
    descriptor.insert("FontName", Object::name(script.base_font()));
    // Both scripts are non-Latin symbolic fonts. Naskh also has serifs.
    descriptor.insert(
        "Flags",
        Object::Integer(match script {
            OpenTypeScript::Arabic => 6,
            OpenTypeScript::Devanagari => 4,
        }),
    );
    descriptor.insert(
        "FontBBox",
        Object::array([
            scaled(bounds.x_min.to_i32(), upem),
            scaled(bounds.y_min.to_i32(), upem),
            scaled(bounds.x_max.to_i32(), upem),
            scaled(bounds.y_max.to_i32(), upem),
        ]),
    );
    descriptor.insert("ItalicAngle", Object::Real(0.0));
    descriptor.insert("Ascent", scaled(ascent, upem));
    descriptor.insert("Descent", scaled(descent, upem));
    descriptor.insert("CapHeight", scaled(cap_height, upem));
    descriptor.insert("StemV", Object::Integer(80));
    descriptor.insert("MissingWidth", Object::Integer(0));
    descriptor.insert("FontFile2", Object::Reference(program));
    descriptor
}

fn descendant(
    script: OpenTypeScript,
    descriptor: ObjectId,
    upem: i32,
    widths: &BTreeMap<u16, i32>,
) -> Dictionary {
    let mut cid_system = Dictionary::new();
    cid_system.insert("Registry", Object::string("Adobe"));
    cid_system.insert("Ordering", Object::string("Identity"));
    cid_system.insert("Supplement", Object::Integer(0));
    let mut width_array = Vec::with_capacity(widths.len() * 2);
    for (&gid, &width) in widths {
        width_array.push(Object::Integer(i64::from(gid)));
        width_array.push(Object::array([scaled(width, upem)]));
    }
    let mut descendant = Dictionary::new();
    descendant.insert("Type", Object::name("Font"));
    descendant.insert("Subtype", Object::name("CIDFontType2"));
    descendant.insert("BaseFont", Object::name(script.base_font()));
    descendant.insert("CIDSystemInfo", Object::Dictionary(cid_system));
    descendant.insert("FontDescriptor", Object::Reference(descriptor));
    descendant.insert("CIDToGIDMap", Object::name("Identity"));
    descendant.insert("DW", Object::Integer(1000));
    descendant.insert("W", Object::Array(width_array));
    descendant
}

fn scaled(value: i32, upem: i32) -> Object {
    let value = i64::from(value) * 1000 / i64::from(upem);
    Object::Integer(value)
}

fn to_unicode(mappings: &BTreeMap<u16, String>) -> String {
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Pdf2Shaped-UCS def\n/CMapType 2 def\n/WMode 0 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let pairs: Vec<(u16, String)> = mappings
        .iter()
        .map(|(&gid, source)| (gid, utf16_hex(source)))
        .collect();
    for chunk in pairs.chunks(100) {
        cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (gid, source) in chunk {
            cmap.push_str(&format!("<{gid:04X}> <{source}>\n"));
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
    cmap
}

fn utf16_hex(text: &str) -> String {
    let mut out = String::new();
    for unit in text.encode_utf16() {
        out.push_str(&format!("{unit:04X}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::utf16_hex;

    #[test]
    fn unicode_mapping_preserves_ligature_sequences_and_surrogates() {
        assert_eq!(utf16_hex("स्त"), "0938094D0924");
        assert_eq!(utf16_hex("😀"), "D83DDE00");
    }
}
