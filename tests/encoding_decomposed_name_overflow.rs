//! An underscore-joined AGL name longer than its fixed buffer is unknown, not
//! a panic while encoding a component's code point.

use pdf2::encoding::glyph_name_character;

#[test]
fn an_oversized_decomposed_glyph_name_is_unknown() {
    assert_eq!(
        glyph_name_character(b"u1F600_u1F600_u1F600_u1F600_u1F600"),
        None
    );
}

#[test]
fn a_ligature_component_name_still_resolves() {
    assert_eq!(glyph_name_character(b"f_f_i"), Some('\u{FB03}'));
}
