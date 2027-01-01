//! Public font `/ToUnicode` mapping model: committed fixtures, simple and
//! composite fonts, multi-byte mappings, ranges, malformed streams and caps.

use pdf2::Document;
use pdf2::Error;
use pdf2::font_unicode::{FontCodeSpaceRange, FontUnicodeEntry};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn stream(dict: &str, data: &[u8]) -> String {
    format!(
        "<< /Length {} {dict} >>\nstream\n{}\nendstream",
        data.len(),
        String::from_utf8_lossy(data)
    )
}

fn open(objects: &[String]) -> Document {
    Document::open(pdf(objects)).expect("fixture opens")
}

fn open_fixture(name: &str) -> Document {
    let bytes = std::fs::read(format!("tests/fixtures/{name}")).expect("read fixture");
    Document::open(bytes).expect("fixture opens")
}

/// A one-page document whose `/F1` is a simple font with `/ToUnicode` `6 0 R`.
fn page_with_cmap(cmap: &[u8]) -> Document {
    open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        stream("", b""),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A /ToUnicode 6 0 R >>"),
        stream("", cmap),
    ])
}

#[test]
fn reads_committed_fixture_maps() {
    let composite = open_fixture("tounicode.pdf");
    let map = composite
        .page_font_unicode_map(0, "F1")
        .expect("composite map")
        .expect("tounicode.pdf has /F1 ToUnicode");
    assert_eq!(
        map.codespace_ranges,
        [FontCodeSpaceRange {
            low: 0x0000,
            high: 0xFFFF,
            code_bytes: 2,
        }]
    );
    assert_eq!(map.entries.len(), 8);
    assert_eq!(map.text(0x0003, 2), Some("A"));
    assert_eq!(map.text(0x0004, 2), Some("D"));
    assert_eq!(map.text(0x0010, 2), Some("a"));
    assert_eq!(map.text(0x0011, 2), Some("b"));
    assert_eq!(map.text(0x0012, 2), Some("c"));
    assert_eq!(map.text(0x0020, 2), Some("x"));
    assert_eq!(map.text(0x0021, 2), Some("y"));
    assert_eq!(map.text(0x0022, 2), Some("z"));
    assert_eq!(map.text(0x0003, 1), None, "width is part of the key");
    assert_eq!(map.text(0x0023, 2), None, "unmapped code");
    assert_eq!(
        map.entries[0],
        FontUnicodeEntry {
            code: 0x0003,
            code_bytes: 2,
            text: String::from("A"),
        }
    );

    let simple = open_fixture("simple-tounicode.pdf");
    let map = simple
        .page_font_unicode_map(0, "F1")
        .expect("simple map")
        .expect("simple-tounicode.pdf has /F1 ToUnicode");
    assert_eq!(
        map.codespace_ranges,
        [FontCodeSpaceRange {
            low: 0x00,
            high: 0xFF,
            code_bytes: 1,
        }]
    );
    assert_eq!(map.text(0x41, 1), Some("\u{3A9}"), "one code to Omega");
    assert_eq!(
        map.text(0x42, 1),
        Some("fi"),
        "one code to several characters"
    );
    assert_eq!(map.text(0x43, 1), Some("a"));
    assert_eq!(map.text(0x44, 1), Some("b"));
    assert_eq!(map.entries.len(), 4);

    let invalid = open_fixture("tounicode-invalid.pdf");
    assert_eq!(
        invalid
            .page_font_unicode_map(0, "F1")
            .expect("/ToUnicode /Identity-H is not a map"),
        None
    );
}

#[test]
fn reads_simple_and_composite_multi_byte_maps() {
    let composite_cmap = b"\
2 begincodespacerange
<00> <7F>
<0000> <FFFF>
endcodespacerange
2 beginbfchar
<0003> <0041>
<0004> <D83DDE00>
endbfchar
2 beginbfrange
<0010> <0012> [<0061> <0062> <0063>]
<0020> <0022> <0078>
endbfrange
";
    let simple_cmap = b"\
1 begincodespacerange
<00> <FF>
endcodespacerange
1 beginbfchar
<41> <0041>
endbfchar
";
    let document = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 null >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A /ToUnicode 7 0 R >>"),
        String::from(
            "<< /Type /Font /Subtype /Type0 /BaseFont /B /Encoding /Identity-H /DescendantFonts [8 0 R] /ToUnicode 9 0 R >>",
        ),
        String::from("<< /Type /Font /Subtype /Type1 /BaseFont /C >>"),
        stream("", simple_cmap),
        String::from("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /B >>"),
        stream("", composite_cmap),
    ]);

    let simple = document
        .page_font_unicode_map(0, "F1")
        .expect("simple")
        .expect("simple map");
    assert_eq!(simple.text(0x41, 1), Some("A"));
    assert_eq!(simple.entries.len(), 1);

    let composite = document
        .page_font_unicode_map(0, "F2")
        .expect("composite")
        .expect("composite map");
    assert_eq!(
        composite.codespace_ranges,
        [
            FontCodeSpaceRange {
                low: 0x00,
                high: 0x7F,
                code_bytes: 1,
            },
            FontCodeSpaceRange {
                low: 0x0000,
                high: 0xFFFF,
                code_bytes: 2,
            },
        ]
    );
    assert_eq!(composite.text(0x0003, 2), Some("A"));
    assert_eq!(
        composite.text(0x0004, 2),
        Some("\u{1F600}"),
        "UTF-16BE surrogate pair"
    );
    assert_eq!(composite.text(0x0010, 2), Some("a"));
    assert_eq!(composite.text(0x0011, 2), Some("b"));
    assert_eq!(composite.text(0x0012, 2), Some("c"));
    assert_eq!(composite.text(0x0020, 2), Some("x"));
    assert_eq!(composite.text(0x0021, 2), Some("y"));
    assert_eq!(composite.text(0x0022, 2), Some("z"));
    assert_eq!(composite.entries.len(), 8);
    assert!(
        composite
            .entries
            .windows(2)
            .all(|pair| (pair[0].code_bytes, pair[0].code) < (pair[1].code_bytes, pair[1].code)),
        "entries are sorted by (code_bytes, code)"
    );

    assert_eq!(
        document.page_font_unicode_map(0, "F3").expect("no map"),
        None
    );
    assert_eq!(
        document.page_font_unicode_map(0, "F4").expect("null entry"),
        None
    );
    assert_eq!(
        document
            .page_font_unicode_map(0, "Missing")
            .expect("unknown name"),
        None
    );

    let bare = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
    ]);
    assert_eq!(
        bare.page_font_unicode_map(0, "F1").expect("no resources"),
        None
    );
    assert!(matches!(
        bare.page_font_unicode_map(1, "F1"),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn refuses_malformed_streams_and_caps() {
    let malformed: &[&[u8]] = &[
        b"1 begincodespacerange <0000> <FFFF>",
        b"1 begincodespacerange <0000> <FFFFFF> endcodespacerange",
        b"1 begincodespacerange <> <> endcodespacerange",
        b"1 beginbfchar <0001> <0041> endbfchar",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfchar <0001> endbfchar",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfchar <001> <0041> endbfchar",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0012> <0010> <0041> endbfrange",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0010> <0012> [<0061>] endbfrange",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0010> <0011> [<0061> <0062> <0063>] endbfrange",
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfchar <0G01> <0041> endbfchar",
    ];
    for case in malformed {
        let document = page_with_cmap(case);
        assert!(
            matches!(
                document.page_font_unicode_map(0, "F1"),
                Err(Error::Malformed { .. })
            ),
            "should refuse: {}",
            String::from_utf8_lossy(case)
        );
    }

    let over_mappings = b"\
1 begincodespacerange <000000> <FFFFFF> endcodespacerange
1 beginbfrange <000000> <100001> <0041> endbfrange
";
    assert!(matches!(
        page_with_cmap(over_mappings).page_font_unicode_map(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let mut ranges = String::from("1 begincodespacerange ");
    for _ in 0..=65_536 {
        ranges.push_str("<00> <FF> ");
    }
    ranges.push_str("endcodespacerange");
    assert!(matches!(
        page_with_cmap(ranges.as_bytes()).page_font_unicode_map(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let text_over = format!(
        "1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
         1 beginbfrange <0000> <FFFF> <{}> endbfrange",
        "41".repeat(600)
    );
    assert!(matches!(
        page_with_cmap(text_over.as_bytes()).page_font_unicode_map(0, "F1"),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn refuses_bad_resources_decode_limits_and_cycles() {
    let capped = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A /ToUnicode 5 0 R >>"),
        stream("", b"1 begincodespacerange <00> <FF> endcodespacerange"),
    ]);
    capped.set_decoded_limit(4);
    assert!(matches!(
        capped.page_font_unicode_map(0, "F1"),
        Err(Error::Limit { limit: 4, .. })
    ));

    // A bogus filter propagates its decode error.
    let bad_filter_doc = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A /ToUnicode 5 0 R >>"),
        stream("/Filter /Bogus", b"data"),
    ]);
    assert!(matches!(
        bad_filter_doc.page_font_unicode_map(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let bad_resources = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font (name) >> >>",
        ),
    ]);
    assert!(matches!(
        bad_resources.page_font_unicode_map(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let bad_entry = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 5 >> >> >>",
        ),
    ]);
    assert!(matches!(
        bad_entry.page_font_unicode_map(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let cycle = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("5 0 R"),
        String::from("4 0 R"),
    ]);
    assert!(matches!(
        cycle.page_font_unicode_map(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let mut entries = String::from("<< ");
    for index in 0..=4096 {
        entries.push_str(&format!("/F{index} null "));
    }
    entries.push_str(">>");
    let over_cap = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font {entries} >> >>"
        ),
    ]);
    let error = over_cap
        .page_font_unicode_map(0, "F1")
        .expect_err("over-cap font resources refused");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. }),
        "unexpected error: {error}"
    );
}

#[test]
fn parse_error_leaves_no_partial_map() {
    let document = page_with_cmap(
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange \
          1 beginbfchar <0001> <0041> endbfchar \
          1 beginbfchar <0002>",
    );
    assert!(
        document.page_font_unicode_map(0, "F1").is_err(),
        "a stream with a valid prefix and a truncated tail is still refused"
    );
}
