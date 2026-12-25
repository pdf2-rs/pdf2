//! Embedded encoding CMaps: parsing, code space splitting, CID mapping and
//! bounds. The parser is public API; malformed input must be an error, never a
//! panic or an unbounded expansion.

use pdf2::{EncodingCMap, Error};

fn parse(text: &str) -> EncodingCMap {
    EncodingCMap::parse(text.as_bytes()).expect("parse")
}

#[test]
fn maps_one_and_two_byte_codes_to_cids() {
    let cmap = parse(
        "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
/CMapName /Custom-H def\n/WMode 0 def\n\
2 begincodespacerange\n<00> <7F>\n<8000> <FFFF>\nendcodespacerange\n\
2 begincidchar\n<41> 10\n<8001> 300\nendcidchar\n\
2 begincidrange\n<20> <22> 20\n<8100> <8101> 400\nendcidrange\n\
endcmap\nend\nend\n",
    );
    assert_eq!(cmap.code_lengths(), &[1, 2]);
    assert_eq!(cmap.max_code_length(), 2);
    assert_eq!(cmap.wmode(), 0);
    assert!(!cmap.vertical());
    assert_eq!(cmap.cid(0x41, 1), Some(10));
    assert_eq!(cmap.cid(0x8001, 2), Some(300));
    assert_eq!(cmap.cid(0x20, 1), Some(20));
    assert_eq!(cmap.cid(0x21, 1), Some(21));
    assert_eq!(cmap.cid(0x22, 1), Some(22));
    assert_eq!(cmap.cid(0x8100, 2), Some(400));
    assert_eq!(cmap.cid(0x8101, 2), Some(401));
    assert_eq!(cmap.cid(0x41, 2), None, "the width is part of the key");
    assert_eq!(cmap.cid(0x7FFF, 2), None);
    assert_eq!(cmap.text(0x41, 1), None, "no usecmap text table");
}

#[test]
fn codes_are_split_by_the_longest_matching_code_space() {
    let cmap = parse(
        "2 begincodespacerange <00> <7F> <9000> <FFFF> endcodespacerange\n\
         1 begincidchar <41> 1 endcidchar",
    );
    // 0x41 is in the one-byte range; taking two bytes would be 0x4180, which is
    // not in the two-byte range, so the longest matching code space is one byte.
    let codes: Vec<(u32, u8)> = cmap.decode(&[0x41, 0x90, 0x01, 0x42]).collect();
    assert_eq!(codes, vec![(0x41, 1), (0x9001, 2), (0x42, 1)]);
    // A byte that matches no code space is skipped, not stalled.
    let skipped: Vec<(u32, u8)> = cmap.decode(&[0x80, 0x41]).collect();
    assert_eq!(skipped, vec![(0x41, 1)]);
}

#[test]
fn wmode_one_is_vertical() {
    let cmap = parse(
        "1 begincodespacerange <00> <FF> endcodespacerange\n\
         /WMode 1 def\n\
         1 begincidchar <41> 7 endcidchar",
    );
    assert_eq!(cmap.wmode(), 1);
    assert!(cmap.vertical());
}

#[test]
fn usecmap_identity_maps_codes_to_themselves() {
    let horizontal = parse(
        "/Identity-H usecmap\n\
         1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
         1 begincidchar <0001> 42 endcidchar",
    );
    assert_eq!(horizontal.code_lengths(), &[2]);
    assert!(!horizontal.vertical());
    assert_eq!(horizontal.cid(0x0001, 2), Some(42));
    assert_eq!(
        horizontal.cid(0x1234, 2),
        Some(0x1234),
        "Identity-H maps the rest to themselves"
    );
    assert_eq!(horizontal.cid(0x1234, 1), None, "Identity is two bytes");

    let vertical = parse("/Identity-V usecmap");
    assert_eq!(vertical.code_lengths(), &[2]);
    assert!(vertical.vertical());
    assert_eq!(vertical.cid(0x0041, 2), Some(0x0041));
}

#[test]
fn usecmap_predefined_supplies_text_and_can_be_overridden() {
    // Shift-JIS: codes map to CIDs from the embedded map (when stated) and the
    // base's code-to-text table supplies extraction text.
    let cmap = parse(
        "/90ms-RKSJ-H usecmap\n\
         1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
         1 begincidchar <93FA> 100 endcidchar",
    );
    assert_eq!(cmap.code_lengths(), &[2]);
    assert_eq!(cmap.cid(0x93FA, 2), Some(100));
    assert_eq!(cmap.cid(0x967B, 2), Some(3722), "the base supplies its CID");
    assert_eq!(cmap.text(0x93FA, 2), Some('\u{65E5}'));
}

#[test]
fn inherited_predefined_codespace_splits_like_the_predefined_table() {
    let cmap = parse("/90ms-RKSJ-H usecmap");
    assert_eq!(cmap.code_lengths(), &[1, 2]);
    assert_eq!(cmap.max_code_length(), 2);
    assert_eq!(cmap.cid(0x93FA, 2), Some(3284));
    assert_eq!(cmap.text(0x93FA, 2), Some('\u{65E5}'));
    let codes: Vec<(u32, u8)> = cmap.decode(&[0x93, 0xFA, 0x96, 0x7B]).collect();
    assert_eq!(codes, vec![(0x93FA, 2), (0x967B, 2)]);
}

#[test]
fn malformed_and_unbounded_cmaps_are_errors() {
    let malformed: &[&[u8]] = &[
        b"1 begincodespacerange <0000> <FFFF>",
        b"1 begincodespacerange <0000> <FF> endcodespacerange",
        b"1 begincodespacerange <FF> <00> endcodespacerange",
        b"1 begincodespacerange <> <> endcodespacerange",
        b"1 begincodespacerange <0000000000> <FFFFFFFFFF> endcodespacerange",
        b"1 begincodespacerange <000> <FFF> endcodespacerange",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidrange <0010> <0001> 1 endcidrange",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidrange <0000> <00FFFFFF> 1 endcidrange",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidrange <0000> <0001> 4294967295 endcidrange",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidchar <41> endcidchar",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidchar <41> -1 endcidchar",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidchar <0000000000> 1 endcidchar",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidchar <4G> 1 endcidchar",
        b"usecmap",
        b"/Unknown-H usecmap",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange /WMode 2 def",
        b"no codespace at all",
        b"1 begincodespacerange <00> <FF> <0000>",
    ];
    for case in malformed {
        let error = EncodingCMap::parse(case).expect_err("must be refused");
        assert!(
            matches!(error, Error::Malformed { .. } | Error::Unsupported { .. }),
            "unexpected error kind: {error}"
        );
    }
}

#[test]
fn bounds_are_checked_before_expansion() {
    let over = b"1 begincodespacerange <00000000> <FFFFFFFF> endcodespacerange\n\
                 1 begincidrange <00000000> <FFFFFFFF> 0 endcidrange";
    let error = EncodingCMap::parse(over).expect_err("more than MAX_MAPPINGS is refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error}");

    let mut ranges = String::new();
    for _ in 0..=65_536 {
        ranges.push_str("<0000> <FFFF> ");
    }
    let text = format!(
        "1 begincodespacerange {} endcodespacerange",
        ranges.trim_end()
    );
    let error = EncodingCMap::parse(text.as_bytes())
        .expect_err("more than MAX_CODESPACE_RANGES is refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error}");
}
