//! Wave-18 text extraction: a `/ToUnicode` value that is not a stream is not a
//! map (9.10.3). The encoding's characters remain extractable instead of the
//! page being refused.

use pdf2::Document;

const UNICODE_INVALID: &[u8] = include_bytes!("fixtures/tounicode-invalid.pdf");

#[test]
fn a_non_stream_tounicode_value_keeps_the_font_encoding() {
    let document = Document::open(UNICODE_INVALID.to_vec()).expect("fixture opens");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("extract"),
        "ABCdef",
        "/ToUnicode /Identity-H names an encoding, not a map; WinAnsi still applies"
    );
}
