use super::{Font, GlyphCache, glyph_id};
use pdf2::Encoding;

fn fixture_font() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fonts/CrimsonText-Regular-subset.ttf"
    ))
    .expect("the committed subset font")
}

fn original_glyph_id(program: &[u8], character: char) -> u16 {
    let id = glyph_id(program, &GlyphCache::default(), character).expect("original Unicode map");
    u16::try_from(id.to_u32()).expect("a 16-bit glyph id")
}

fn cmap_location(program: &[u8]) -> (usize, usize, usize) {
    let tables = usize::from(u16::from_be_bytes([program[4], program[5]]));
    for index in 0..tables {
        let record = 12 + index * 16;
        if &program[record..record + 4] != b"cmap" {
            continue;
        }
        let offset = u32::from_be_bytes([
            program[record + 8],
            program[record + 9],
            program[record + 10],
            program[record + 11],
        ]) as usize;
        let length = u32::from_be_bytes([
            program[record + 12],
            program[record + 13],
            program[record + 14],
            program[record + 15],
        ]) as usize;
        return (record, offset, length);
    }
    panic!("the subset has a cmap table");
}

fn with_cmap_subtables(program: &[u8], records: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let (record, offset, capacity) = cmap_location(program);
    let mut table = Vec::new();
    table.extend_from_slice(&0_u16.to_be_bytes());
    table.extend_from_slice(
        &u16::try_from(records.len())
            .expect("record count")
            .to_be_bytes(),
    );
    let mut subtable_offset = 4 + records.len() * 8;
    for (platform, encoding, subtable) in records {
        table.extend_from_slice(&platform.to_be_bytes());
        table.extend_from_slice(&encoding.to_be_bytes());
        table.extend_from_slice(
            &u32::try_from(subtable_offset)
                .expect("subtable offset")
                .to_be_bytes(),
        );
        subtable_offset += subtable.len();
    }
    for (_, _, subtable) in records {
        table.extend_from_slice(subtable);
    }
    assert!(table.len() <= capacity, "the replacement cmap fits");
    let mut data = program.to_vec();
    data[offset..offset + table.len()].copy_from_slice(&table);
    data[record + 12..record + 16].copy_from_slice(
        &u32::try_from(table.len())
            .expect("cmap length")
            .to_be_bytes(),
    );
    data
}

fn format0(mappings: &[(u8, u16)]) -> Vec<u8> {
    let mut table = vec![0_u8; 262];
    table[2..4].copy_from_slice(&262_u16.to_be_bytes());
    for (code, glyph) in mappings {
        table[6 + usize::from(*code)] = u8::try_from(*glyph).expect("format 0 glyph id");
    }
    table
}

fn format4(mappings: &[(u16, u16)]) -> Vec<u8> {
    let mut segments = mappings.to_vec();
    segments.sort_unstable_by_key(|&(code, _)| code);
    segments.push((0xFFFF, 0));
    let count = segments.len();
    let entry_selector = count.ilog2() as usize;
    let search_range = 2 * (1_usize << entry_selector);
    let mut table = Vec::new();
    for value in [
        4,
        16 + count * 8,
        0,
        count * 2,
        search_range,
        entry_selector,
        count * 2 - search_range,
    ] {
        table.extend_from_slice(&u16::try_from(value).expect("format 4 header").to_be_bytes());
    }
    for (code, _) in &segments {
        table.extend_from_slice(&code.to_be_bytes());
    }
    table.extend_from_slice(&0_u16.to_be_bytes());
    for (code, _) in &segments {
        table.extend_from_slice(&code.to_be_bytes());
    }
    for (code, glyph) in &segments {
        table.extend_from_slice(&(*glyph).wrapping_sub(*code).to_be_bytes());
    }
    for _ in &segments {
        table.extend_from_slice(&0_u16.to_be_bytes());
    }
    assert_eq!(table.len(), 16 + count * 8);
    table
}

fn without_cmap(program: &[u8]) -> Vec<u8> {
    let (record, _, _) = cmap_location(program);
    let mut data = program.to_vec();
    data[record..record + 4].copy_from_slice(b"zzzz");
    data
}

#[test]
fn format0_symbol_cmap_uses_direct_code_fallback() {
    let program = fixture_font();
    let a = original_glyph_id(&program, 'A');
    let data = with_cmap_subtables(&program, &[(3, 0, format0(&[(b'A', a)]))]);
    let symbolic = Font::true_type_with_symbolic(Encoding::standard(), data.clone(), true)
        .expect("symbolic format 0 font");
    let fallback = Font::true_type(Encoding::standard(), data).expect("public constructor");
    let expected = Font::true_type(Encoding::standard(), program).expect("original font");
    for font in [&symbolic, &fallback] {
        assert!(font.has_character_map());
        assert_eq!(font.glyph(b'A'), expected.glyph(b'A'));
    }
}

#[test]
fn format4_symbol_cmap_prefers_f000_and_then_uses_bare_codes() {
    let program = fixture_font();
    let a = original_glyph_id(&program, 'A');
    let b = original_glyph_id(&program, 'B');
    let symbol = format4(&[(0x41, a), (0x42, a), (0xF041, b)]);
    let data = with_cmap_subtables(&program, &[(3, 0, symbol)]);
    let font = Font::true_type_with_symbolic(Encoding::standard(), data, true)
        .expect("symbolic format 4 font");
    let expected = Font::true_type(Encoding::standard(), program).expect("original font");
    assert!(font.has_character_map());
    assert_eq!(font.glyph(b'A'), expected.glyph(b'B'), "F041 beats bare 41");
    assert_eq!(
        font.glyph(b'B'),
        expected.glyph(b'A'),
        "bare 42 is the fallback"
    );
}

#[test]
fn dual_cmaps_follow_symbolic_flags_and_keep_unicode_authority() {
    let program = fixture_font();
    let a = original_glyph_id(&program, 'A');
    let b = original_glyph_id(&program, 'B');
    let c = original_glyph_id(&program, 'C');
    let unicode = format0(&[(b'A', a), (b'C', c)]);
    let symbol = format4(&[(0x41, a), (0xF041, b), (0xF042, a)]);
    let data = with_cmap_subtables(&program, &[(3, 1, unicode), (3, 0, symbol)]);
    let symbolic = Font::true_type_with_symbolic(Encoding::standard(), data.clone(), true)
        .expect("symbolic dual-cmap font");
    let plain = Font::true_type(Encoding::standard(), data).expect("non-symbolic dual-cmap font");
    let expected = Font::true_type(Encoding::standard(), program).expect("original font");
    assert_ne!(expected.glyph(b'A'), expected.glyph(b'B'));
    assert_eq!(symbolic.glyph(b'A'), expected.glyph(b'B'));
    assert_eq!(plain.glyph(b'A'), expected.glyph(b'A'));
    assert_eq!(plain.glyph(b'B'), expected.glyph(b'A'), "symbol fallback");
    assert_eq!(symbolic.glyph(b'B'), expected.glyph(b'A'));
    assert_eq!(
        symbolic.glyph(b'C'),
        expected.glyph(b'C'),
        "Unicode fallback"
    );
}

#[test]
fn unconsultable_and_missing_cmaps_remain_refused() {
    let program = fixture_font();
    let a = original_glyph_id(&program, 'A');
    let unknown = with_cmap_subtables(&program, &[(3, 2, format0(&[(b'A', a)]))]);
    for data in [unknown, without_cmap(&program)] {
        for symbolic in [false, true] {
            let font = Font::true_type_with_symbolic(Encoding::standard(), data.clone(), symbolic)
                .expect("the sfnt still parses");
            assert!(!font.has_character_map());
            assert!(font.glyph(b'A').is_none());
        }
    }
}
