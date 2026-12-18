use pdf2::encoding::pdfdoc_decode;

#[test]
fn utf16_be_decodes_surrogate_pairs_and_bad_units() {
    let emoji = [0xFE, 0xFF, 0xD8, 0x3D, 0xDE, 0x00];
    assert_eq!(pdfdoc_decode(&emoji), "😀");
    let lone = [0xFE, 0xFF, 0xD8, 0x3D];
    assert_eq!(pdfdoc_decode(&lone), "\u{FFFD}");
    let odd = [0xFE, 0xFF, 0x00, 0x61, 0x00];
    assert_eq!(pdfdoc_decode(&odd), "a");
}
