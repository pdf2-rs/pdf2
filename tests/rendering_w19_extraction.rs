//! Wave-19 text extraction: an `/ActualText` sequence whose content paints no
//! text still contributes its replacement (14.9.4), and simple-font glyph
//! names follow the Adobe Glyph List algorithm (D.2).

use pdf2::Document;

const ACTUALTEXT_NONTEXT: &[u8] = include_bytes!("fixtures/actualtext-nontext.pdf");
const GLYPH_NAMES_AGL: &[u8] = include_bytes!("fixtures/glyph-names-agl.pdf");

#[test]
fn actualtext_around_nontext_content_still_extracts() {
    let document = Document::open(ACTUALTEXT_NONTEXT.to_vec()).expect("fixture opens");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("extract"),
        "Visible Figure 1",
        "the replacement follows the preceding line at the text position"
    );
}

#[test]
fn glyph_names_follow_the_adobe_glyph_list_algorithm() {
    let document = Document::open(GLYPH_NAMES_AGL.to_vec()).expect("fixture opens");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("extract"),
        "\u{FB03}A\u{20AC}\u{1F600}\u{FB01}",
        "underscore ligatures, alternate suffixes and uni/u names resolve"
    );
}
