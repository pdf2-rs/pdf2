//! Page font encoding details: name, base, differences, CMap details,
//! malformed fields and bounded refusals.

use pdf2::{
    Document, Error, FontCMapDetail, FontCMapSystemInfo, FontEncodingDetail,
    FontEncodingDifference, FontUseCMap, ObjectId,
};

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

/// A one-page document whose `/Resources /Font` is `fonts`.
fn with_fonts(fonts: &str, extra: &[String]) -> Vec<String> {
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << {fonts} >> >> >>"
        ),
    ];
    objects.extend_from_slice(extra);
    objects
}

/// A one-page document whose `/F1` carries the given `/Encoding` value text
/// (empty for no `/Encoding`) and extra objects.
fn with_encoding(encoding: &str, extra: &[String]) -> Document {
    let font = if encoding.is_empty() {
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A >>")
    } else {
        format!("<< /Type /Font /Subtype /TrueType /BaseFont /A /Encoding {encoding} >>")
    };
    let mut objects = with_fonts("/F1 4 0 R", extra);
    objects.insert(3, font);
    open(&objects)
}

#[test]
fn reads_name_and_absent_encodings_in_font_order() {
    let document = open(&with_fonts(
        "/F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 null /F5 7 0 R",
        &[
            String::from(
                "<< /Type /Font /Subtype /TrueType /BaseFont /A /Encoding /WinAnsiEncoding >>",
            ),
            String::from("<< /Type /Font /Subtype /Type0 /BaseFont /B /Encoding /Identity-H >>"),
            String::from("<< /Type /Font /Subtype /Type1 /BaseFont /C >>"),
            String::from("<< /Type /Font /Subtype /Type1 /BaseFont /D /Encoding null >>"),
        ],
    ));
    let details = document.page_font_encodings(0).expect("encodings");
    assert_eq!(details.len(), 4, "null font entry skipped");
    assert_eq!(
        details[0],
        FontEncodingDetail {
            name: String::from("F1"),
            object: Some(ObjectId::new(4, 0)),
            encoding_type: None,
            encoding_name: Some(String::from("WinAnsiEncoding")),
            base_encoding: None,
            differences: Vec::new(),
            cmap: None,
        }
    );
    assert_eq!(details[1].name, "F2");
    assert_eq!(details[1].encoding_name.as_deref(), Some("Identity-H"));
    assert!(details[1].cmap.is_none());
    assert_eq!(details[2].name, "F3");
    assert_eq!(details[2].encoding_name, None);
    assert_eq!(details[3].name, "F5");
    assert_eq!(details[3].encoding_name, None);
}

#[test]
fn reads_encoding_dictionary_and_differences() {
    let document = with_encoding(
        "5 0 R",
        &[
            String::from("<< /Type /Encoding /BaseEncoding 6 0 R /Differences 7 0 R /Extra 1 >>"),
            String::from("/MacRomanEncoding"),
            String::from("[65 /A /bullet 67 /eacute 255 /End]"),
        ],
    );
    let details = document.page_font_encodings(0).expect("encodings");
    assert_eq!(details.len(), 1);
    let detail = &details[0];
    assert_eq!(detail.name, "F1");
    assert_eq!(detail.encoding_name, None);
    assert_eq!(detail.encoding_type.as_deref(), Some("Encoding"));
    assert_eq!(detail.base_encoding.as_deref(), Some("MacRomanEncoding"));
    assert_eq!(
        detail.differences,
        [
            FontEncodingDifference {
                code: 65,
                glyph: String::from("A"),
            },
            FontEncodingDifference {
                code: 66,
                glyph: String::from("bullet"),
            },
            FontEncodingDifference {
                code: 67,
                glyph: String::from("eacute"),
            },
            FontEncodingDifference {
                code: 255,
                glyph: String::from("End"),
            },
        ]
    );
    assert!(detail.cmap.is_none());

    let minimal = with_encoding("<< /Differences null /BaseEncoding null >>", &[]);
    let details = minimal.page_font_encodings(0).expect("null fields absent");
    assert_eq!(details[0].base_encoding, None);
    assert!(details[0].differences.is_empty());
    assert_eq!(details[0].encoding_type, None);
}

#[test]
fn reads_embedded_cmap_details() {
    let document = with_encoding(
        "5 0 R",
        &[
            stream(
                "/Type /CMap /CMapName /Test-H \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /WMode 1 /UseCMap /Identity-H",
                b"1 begincodespacerange <0000> <FFFF> endcodespacerange",
            ),
            stream(
                "/Type /CMap /CMapName /Base-H /CIDSystemInfo 10 0 R /WMode 0 /UseCMap 9 0 R",
                b"",
            ),
            String::from("<< /Registry (Adobe) /Ordering (UCS) /Supplement 4 >>"),
        ],
    );
    let details = document.page_font_encodings(0).expect("encodings");
    assert_eq!(details.len(), 1);
    let detail = &details[0];
    assert_eq!(detail.encoding_name, None);
    assert_eq!(detail.encoding_type, None);
    assert_eq!(detail.base_encoding, None);
    assert!(detail.differences.is_empty());
    assert_eq!(
        detail.cmap,
        Some(FontCMapDetail {
            cmap_type: Some(String::from("CMap")),
            cmap_name: Some(String::from("Test-H")),
            cid_system_info: Some(FontCMapSystemInfo {
                registry: Some(String::from("Adobe")),
                ordering: Some(String::from("Identity")),
                supplement: Some(0),
            }),
            wmode: Some(1),
            use_cmap: Some(FontUseCMap::Name(String::from("Identity-H"))),
        })
    );

    let stream_base = with_encoding(
        "5 0 R",
        &[
            stream(
                "/Type /CMap /CMapName /Base-H /CIDSystemInfo 7 0 R /WMode 0 /UseCMap 6 0 R",
                b"",
            ),
            stream("/Type /CMap /CMapName /Inner-H", b""),
            String::from("<< /Registry (Adobe) /Ordering (UCS) /Supplement 4 >>"),
        ],
    );
    let detail = &stream_base.page_font_encodings(0).expect("cmap base")[0];
    assert_eq!(
        detail.cmap,
        Some(FontCMapDetail {
            cmap_type: Some(String::from("CMap")),
            cmap_name: Some(String::from("Base-H")),
            cid_system_info: Some(FontCMapSystemInfo {
                registry: Some(String::from("Adobe")),
                ordering: Some(String::from("UCS")),
                supplement: Some(4),
            }),
            wmode: Some(0),
            use_cmap: Some(FontUseCMap::Stream(Some(ObjectId::new(6, 0)))),
        })
    );

    let bare = with_encoding("5 0 R", &[stream("/Type /CMap", b"")]);
    let detail = &bare.page_font_encodings(0).expect("bare cmap")[0];
    assert_eq!(
        detail.cmap,
        Some(FontCMapDetail {
            cmap_type: Some(String::from("CMap")),
            ..FontCMapDetail::default()
        })
    );
}

#[test]
fn refuses_malformed_encoding_fields() {
    let cases: &[(&str, &[String])] = &[
        ("42", &[]),
        ("<< /Type /Other >>", &[]),
        ("<< /Type 4 >>", &[]),
        ("<< /BaseEncoding /StandardEncoding >>", &[]),
        ("<< /BaseEncoding /Bogus >>", &[]),
        ("<< /BaseEncoding 7 >>", &[]),
        ("<< /Differences 7 >>", &[]),
        ("<< /Differences [/A] >>", &[]),
        ("<< /Differences [65 42] >>", &[]),
        ("<< /Differences [65] >>", &[]),
        ("<< /Differences [-1 /A] >>", &[]),
        ("<< /Differences [256 /A] >>", &[]),
        ("<< /Differences [255 /A /B] >>", &[]),
        ("<< /Type /CMap /CMapName 4 >>", &[]),
        ("<< /Type /Other >>", &[]),
        ("<< /Type /CMap /CIDSystemInfo << /Supplement -1 >> >>", &[]),
        ("<< /Type /CMap /CIDSystemInfo << /Registry 4 >> >>", &[]),
        ("<< /Type /CMap /CIDSystemInfo 4 >>", &[]),
        ("<< /Type /CMap /WMode 2 >>", &[]),
        ("<< /Type /CMap /WMode /Vertical >>", &[]),
        ("<< /Type /CMap /UseCMap 4 >>", &[]),
    ];
    for (encoding, extra) in cases {
        let document = with_encoding(encoding, extra);
        assert!(
            matches!(
                document.page_font_encodings(0),
                Err(Error::Malformed { .. })
            ),
            "should refuse /Encoding {encoding}"
        );
    }

    // Wrong-typed stream /Type is refused too.
    let bad_type = with_encoding("5 0 R", &[stream("/Type /Other /CMapName /X", b"")]);
    assert!(matches!(
        bad_type.page_font_encodings(0),
        Err(Error::Malformed { .. })
    ));

    // Null optional CMap fields are treated as absent.
    let nulls = with_encoding(
        "5 0 R",
        &[stream(
            "/Type /CMap /CMapName null /CIDSystemInfo null /WMode null /UseCMap null",
            b"",
        )],
    );
    assert_eq!(
        nulls.page_font_encodings(0).expect("nulls")[0].cmap,
        Some(FontCMapDetail {
            cmap_type: Some(String::from("CMap")),
            ..FontCMapDetail::default()
        })
    );
}

#[test]
fn enforces_bounds_and_resource_rules() {
    let mut differences = String::from("[");
    for index in 0..=4096 {
        if index > 0 {
            differences.push(' ');
        }
        differences.push_str("65 /A");
    }
    differences.push(']');
    let document = with_encoding(&format!("<< /Differences {differences} >>"), &[]);
    assert!(matches!(
        document.page_font_encodings(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut dict = String::from("<< ");
    for index in 0..=4096 {
        dict.push_str(&format!("/K{index} 1 "));
    }
    dict.push_str(">>");
    let document = with_encoding(&dict, &[]);
    assert!(matches!(
        document.page_font_encodings(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_name = "A".repeat(4097);
    let document = with_encoding(&format!("/{long_name}"), &[]);
    assert!(matches!(
        document.page_font_encodings(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut fonts = String::new();
    for index in 0..=4096 {
        fonts.push_str(&format!("/F{index} null "));
    }
    let document = open(&with_fonts(&fonts, &[]));
    assert!(matches!(
        document.page_font_encodings(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let bad_entry = open(&with_fonts("/F1 5", &[]));
    assert!(matches!(
        bad_entry.page_font_encodings(0),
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
        bad_resources.page_font_encodings(0),
        Err(Error::Malformed { .. })
    ));

    let cycle = with_encoding("5 0 R", &[String::from("5 0 R")]);
    assert!(matches!(
        cycle.page_font_encodings(0),
        Err(Error::Malformed { .. })
    ));

    let bare = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
    ]);
    assert!(bare.page_font_encodings(0).expect("no fonts").is_empty());
    assert!(matches!(
        bare.page_font_encodings(1),
        Err(Error::Malformed { .. })
    ));
}
