//! Page Type 3 font resource details (§9.6.5): fields, defaults, malformed
//! input and bounds.

use pdf2::{Document, Error, ObjectId, Rect, Type3FontResources};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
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

fn type3_page(extra: &str) -> Document {
    open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        format!("<< /Type /Font /Subtype /Type3 {extra} >>"),
    ])
}

#[test]
fn reads_type3_font_details_in_resource_order() {
    let doc = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /Null 7 0 R /Alias 4 0 R >> >> >>",
        ),
        String::from(
            "<< /Type /Font /Subtype /Type3 /Name /F1 \
             /FontBBox [500 500 -5 -5] /FontMatrix [0.002 0 0 0.002 0 0] \
             /CharProcs << /A 8 0 R /B 9 0 R /Gap null >> \
             /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /A 66 /B] >> \
             /FirstChar 65 /LastChar 66 /Widths [500 600] \
             /Resources << /XObject << /Im1 10 0 R >> /Font << /F2 5 0 R >> /ProcSet [/PDF] >> \
             /ToUnicode 11 0 R >>",
        ),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica >>"),
        String::from(
            "<< /Type /Font /Subtype /Type3 /FontBBox null /FontMatrix null \
             /CharProcs null /Resources null /Encoding null /FirstChar null \
             /LastChar null /Widths null /ToUnicode null >>",
        ),
        String::from("null"),
        stream("", b"500 0 0 0 500 500 d1"),
        stream("", b"0 0 500 500 re f"),
        stream("", b""),
        stream("", b"CMap"),
    ]);

    let fonts = doc.page_type3_fonts(0).expect("details");
    assert_eq!(
        fonts.len(),
        3,
        "Type3 entries plus an alias; others skipped"
    );

    let full = &fonts[0];
    assert_eq!(full.name, "F1");
    assert_eq!(full.object, Some(ObjectId::new(4, 0)));
    assert_eq!(full.subtype.as_deref(), Some("Type3"));
    assert_eq!(full.font_bbox, Some(Rect::new(-5.0, -5.0, 500.0, 500.0)));
    assert_eq!(full.font_matrix, [0.002, 0.0, 0.0, 0.002, 0.0, 0.0]);
    assert_eq!(full.char_procs.len(), 2, "null glyph entry is skipped");
    assert_eq!(full.char_procs[0].name, "A");
    assert_eq!(full.char_procs[0].stream, Some(ObjectId::new(8, 0)));
    assert_eq!(full.char_procs[1].name, "B");
    assert_eq!(full.char_procs[1].stream, Some(ObjectId::new(9, 0)));
    assert_eq!(
        full.resources,
        Some(Type3FontResources {
            entries: 3,
            ext_gstates: 0,
            color_spaces: 0,
            patterns: 0,
            shadings: 0,
            xobjects: 1,
            fonts: 1,
            properties: 0,
        })
    );
    assert_eq!(
        full.encoding.as_deref(),
        Some("WinAnsiEncoding (4 differences)")
    );
    assert_eq!(full.first_char, Some(65));
    assert_eq!(full.last_char, Some(66));
    assert_eq!(full.widths, Some(vec![500.0, 600.0]));
    assert!(full.to_unicode);

    let defaults = &fonts[1];
    assert_eq!(defaults.name, "F3");
    assert_eq!(defaults.object, Some(ObjectId::new(6, 0)));
    assert_eq!(defaults.subtype.as_deref(), Some("Type3"));
    assert_eq!(defaults.font_bbox, None);
    assert_eq!(defaults.font_matrix, [0.001, 0.0, 0.0, 0.001, 0.0, 0.0]);
    assert!(defaults.char_procs.is_empty());
    assert_eq!(defaults.resources, None);
    assert_eq!(defaults.encoding, None);
    assert_eq!(defaults.first_char, None);
    assert_eq!(defaults.last_char, None);
    assert_eq!(defaults.widths, None);
    assert!(!defaults.to_unicode);

    let alias = &fonts[2];
    assert_eq!(alias.name, "Alias");
    assert_eq!(alias.object, Some(ObjectId::new(4, 0)));
    assert_eq!(alias.font_bbox, full.font_bbox);
    assert_eq!(alias.char_procs, full.char_procs);

    let empty = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
    ]);
    assert!(empty.page_type3_fonts(0).expect("absent").is_empty());
    assert!(matches!(
        empty.page_type3_fonts(1),
        Err(Error::Malformed { .. })
    ));

    let null_fonts = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font null >> >>",
        ),
    ]);
    assert!(null_fonts.page_type3_fonts(0).expect("null").is_empty());
}

#[test]
fn reads_indirect_type3_fields_and_encoding_forms() {
    let doc = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 7 0 R >> >> >>",
        ),
        String::from(
            "<< /Type /Font /Subtype 8 0 R /FontBBox 9 0 R /FontMatrix 10 0 R \
             /CharProcs 11 0 R /Resources 12 0 R /Encoding 13 0 R \
             /FirstChar 14 0 R /LastChar 15 0 R /Widths 16 0 R /ToUnicode 17 0 R >>",
        ),
        String::from("<< /Type /Font /Subtype /Type3 /Encoding << /Differences [65 /A] >> >>"),
        String::from(
            "<< /Type /Font /Subtype /Type3 /Encoding << /BaseEncoding /MacRomanEncoding >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type3 /Encoding << >> >>"),
        String::from("/Type3"),
        String::from("[0 0 100 100]"),
        String::from("[1 0 0 1 10 20]"),
        String::from("<< /g 18 0 R >>"),
        String::from(
            "<< /ExtGState << /GS1 1 >> /ColorSpace << /C1 /DeviceRGB >> \
             /Pattern << /P1 1 >> /Shading << /S1 1 >> /XObject << /X1 1 >> \
             /Font << /F 1 >> /Properties << /Pr 1 >> >>",
        ),
        String::from("/WinAnsiEncoding"),
        String::from("1"),
        String::from("2"),
        String::from("[100 200]"),
        String::from("19 0 R"),
        stream("", b"0 0 1 1 re f"),
        stream("", b"CMap"),
    ]);

    let fonts = doc.page_type3_fonts(0).expect("details");
    assert_eq!(fonts.len(), 4);
    let first = &fonts[0];
    assert_eq!(first.name, "F1");
    assert_eq!(first.object, Some(ObjectId::new(4, 0)));
    assert_eq!(first.subtype.as_deref(), Some("Type3"));
    assert_eq!(first.font_bbox, Some(Rect::new(0.0, 0.0, 100.0, 100.0)));
    assert_eq!(first.font_matrix, [1.0, 0.0, 0.0, 1.0, 10.0, 20.0]);
    assert_eq!(
        first.char_procs,
        vec![pdf2::Type3CharProc {
            name: String::from("g"),
            stream: Some(ObjectId::new(18, 0)),
        }]
    );
    assert_eq!(
        first.resources,
        Some(Type3FontResources {
            entries: 7,
            ext_gstates: 1,
            color_spaces: 1,
            patterns: 1,
            shadings: 1,
            xobjects: 1,
            fonts: 1,
            properties: 1,
        })
    );
    assert_eq!(first.encoding.as_deref(), Some("WinAnsiEncoding"));
    assert_eq!(first.first_char, Some(1));
    assert_eq!(first.last_char, Some(2));
    assert_eq!(first.widths, Some(vec![100.0, 200.0]));
    assert!(first.to_unicode);

    assert_eq!(fonts[1].encoding.as_deref(), Some("custom (2 differences)"));
    assert_eq!(fonts[2].encoding.as_deref(), Some("MacRomanEncoding"));
    assert_eq!(fonts[3].encoding.as_deref(), Some("custom"));
}

#[test]
fn refuses_malformed_type3_fields() {
    let bad = [
        "/FontBBox 5",
        "/FontBBox [0 0 10]",
        "/FontBBox [0 0 10 (x)]",
        "/FontMatrix 5",
        "/FontMatrix [1 0 0 1 0]",
        "/FontMatrix [1 0 0 1 0 (x)]",
        "/CharProcs 5",
        "/CharProcs << /A 5 >>",
        "/Resources 5",
        "/Resources << /Font 5 >>",
        "/Encoding 5",
        "/Encoding (WinAnsiEncoding)",
        "/Encoding << /BaseEncoding 5 >>",
        "/Encoding << /Differences 5 >>",
        "/Encoding << /Differences [65 (x)] >>",
        "/Encoding << /Differences [-1 /A] >>",
        "/FirstChar (x)",
        "/LastChar /x",
        "/Widths 5",
        "/Widths [100 (x)]",
    ];
    for extra in bad {
        let doc = type3_page(extra);
        assert!(
            matches!(doc.page_type3_fonts(0), Err(Error::Malformed { .. })),
            "{extra}"
        );
    }

    let bad_resources = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font 5 >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type3 >>"),
    ]);
    assert!(matches!(
        bad_resources.page_type3_fonts(0),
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
        bad_entry.page_type3_fonts(0),
        Err(Error::Malformed { .. })
    ));

    let cycle = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type3 /FontBBox 5 0 R >>"),
        String::from("5 0 R"),
    ]);
    assert!(matches!(
        cycle.page_type3_fonts(0),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn refuses_oversized_type3_entries() {
    let mut fonts = String::new();
    for index in 0..=4096 {
        fonts.push_str(&format!("/F{index} 4 0 R "));
    }
    let doc = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << {fonts} >> >> >>"
        ),
        String::from("<< /Type /Font /Subtype /TrueType >>"),
    ]);
    let error = doc.page_type3_fonts(0).expect_err("over-cap font entries");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. }),
        "{error}"
    );

    let mut procs = String::new();
    for index in 0..=4096 {
        procs.push_str(&format!("/g{index} 5 0 R "));
    }
    let doc = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        format!("<< /Type /Font /Subtype /Type3 /CharProcs << {procs} >> >>"),
        stream("", b""),
    ]);
    let error = doc.page_type3_fonts(0).expect_err("over-cap char procs");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. })
            && error.to_string().contains("/CharProcs"),
        "{error}"
    );

    let mut widths = String::new();
    for _ in 0..=4096 {
        widths.push_str("500 ");
    }
    let error = type3_page(&format!("/Widths [{widths}]"))
        .page_type3_fonts(0)
        .expect_err("over-cap widths");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. })
            && error.to_string().contains("/Widths"),
        "{error}"
    );

    let mut differences = String::new();
    for _ in 0..=4096 {
        differences.push_str("0 ");
    }
    let error = type3_page(&format!("/Encoding << /Differences [{differences}] >>"))
        .page_type3_fonts(0)
        .expect_err("over-cap differences");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. })
            && error.to_string().contains("/Differences"),
        "{error}"
    );

    let mut bundle = String::new();
    for index in 0..=4096 {
        bundle.push_str(&format!("/K{index} {index} "));
    }
    let error = type3_page(&format!("/Resources << {bundle} >>"))
        .page_type3_fonts(0)
        .expect_err("over-cap resources");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. })
            && error.to_string().contains("/Resources"),
        "{error}"
    );

    let mut category = String::new();
    for index in 0..=4096 {
        category.push_str(&format!("/F{index} {index} "));
    }
    let error = type3_page(&format!("/Resources << /Font << {category} >> >>"))
        .page_type3_fonts(0)
        .expect_err("over-cap resource category");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. })
            && error.to_string().contains("category"),
        "{error}"
    );

    let long_glyph = "A".repeat(4097);
    let error = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        format!("<< /Type /Font /Subtype /Type3 /CharProcs << /{long_glyph} 5 0 R >> >>"),
        stream("", b""),
    ])
    .page_type3_fonts(0)
    .expect_err("over-long glyph name");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. }),
        "{error}"
    );
}
