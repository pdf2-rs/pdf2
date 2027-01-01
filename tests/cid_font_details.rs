//! Page CID font descendant details: CIDFontType0/2, metrics, maps, bounded
//! absences and refusals.

use pdf2::{
    CidDefaultVerticalMetrics, CidToGidMap, CidVerticalEntry, CidVerticalMetrics, CidWidthEntry,
    Document, Error, ObjectId,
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

/// One composite font whose single descendant has the given fields.
fn cid_document(fields: &str) -> Document {
    open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts [5 0 R] >>"),
        format!("<< /Type /Font /Subtype /CIDFontType2 {fields} >>"),
    ])
}

#[test]
fn page_cid_fonts_reads_type0_and_type2_descendants() {
    let document = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R /F2 6 0 R /F3 10 0 R /F4 12 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts [5 0 R 9 0 R] >>"),
        String::from(
            "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /CNS0 /CIDSystemInfo << /Registry (Adobe) /Ordering (CNS1) /Supplement 2 >> /FontDescriptor 7 0 R /DW 1000 /W [1 [500 600] 5 7 250] /DW2 [880 -1000] /W2 [1 [-800 0 900] 10 12 -600 0 800] /CIDToGIDMap /Identity >>",
        ),
        String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts [8 0 R] >>"),
        String::from("<< /Type /FontDescriptor /FontName /CNS0 >>"),
        String::from(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Identity /CIDSystemInfo 13 0 R /FontDescriptor 7 0 R /DW 1200 /W [100 200 500] /CIDToGIDMap 14 0 R >>",
        ),
        String::from("<< /Type /Font /Subtype /Type1 >>"),
        String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts [11 0 R] >>"),
        String::from("<< /Type /Font /Subtype /CIDFontType0 >>"),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica >>"),
        String::from("<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"),
        stream("", b"map"),
    ]);

    let details = document.page_cid_fonts(0).expect("cid fonts");
    assert_eq!(details.len(), 3, "Type1 and missing-subtype skipped");

    let cns = &details[0];
    assert_eq!(cns.name, "F1");
    assert_eq!(cns.object, Some(ObjectId::new(4, 0)));
    assert_eq!(cns.descendant, 0);
    assert_eq!(cns.descendant_object, Some(ObjectId::new(5, 0)));
    assert_eq!(cns.subtype.as_deref(), Some("CIDFontType0"));
    assert_eq!(cns.base_font.as_deref(), Some("CNS0"));
    let info = cns.cid_system_info.as_ref().expect("CIDSystemInfo");
    assert_eq!(info.registry.as_deref(), Some("Adobe"));
    assert_eq!(info.ordering.as_deref(), Some("CNS1"));
    assert_eq!(info.supplement, Some(2));
    assert_eq!(cns.font_descriptor, Some(ObjectId::new(7, 0)));
    assert_eq!(cns.default_width, Some(1000));
    assert_eq!(
        cns.widths,
        Some(vec![
            CidWidthEntry::Consecutive {
                first_cid: 1,
                widths: vec![500.0, 600.0],
            },
            CidWidthEntry::Range {
                first_cid: 5,
                last_cid: 7,
                width: 250.0,
            },
        ])
    );
    assert_eq!(
        cns.default_vertical_metrics,
        Some(CidDefaultVerticalMetrics {
            v1y: 880.0,
            w1y: -1000.0,
        })
    );
    assert_eq!(
        cns.vertical_widths,
        Some(vec![
            CidVerticalEntry::Consecutive {
                first_cid: 1,
                metrics: vec![CidVerticalMetrics {
                    w1y: -800.0,
                    v1x: 0.0,
                    v1y: 900.0,
                }],
            },
            CidVerticalEntry::Range {
                first_cid: 10,
                last_cid: 12,
                metrics: CidVerticalMetrics {
                    w1y: -600.0,
                    v1x: 0.0,
                    v1y: 800.0,
                },
            },
        ])
    );
    assert_eq!(cns.cid_to_gid_map, Some(CidToGidMap::Identity));

    let identity = &details[1];
    assert_eq!(identity.name, "F2");
    assert_eq!(identity.object, Some(ObjectId::new(6, 0)));
    assert_eq!(identity.descendant_object, Some(ObjectId::new(8, 0)));
    assert_eq!(identity.subtype.as_deref(), Some("CIDFontType2"));
    assert_eq!(identity.base_font.as_deref(), Some("Identity"));
    let info = identity.cid_system_info.as_ref().expect("indirect info");
    assert_eq!(info.registry.as_deref(), Some("Adobe"));
    assert_eq!(info.ordering.as_deref(), Some("Identity"));
    assert_eq!(info.supplement, Some(0));
    assert_eq!(identity.font_descriptor, Some(ObjectId::new(7, 0)));
    assert_eq!(identity.default_width, Some(1200));
    assert_eq!(
        identity.widths,
        Some(vec![CidWidthEntry::Range {
            first_cid: 100,
            last_cid: 200,
            width: 500.0,
        }])
    );
    assert_eq!(identity.default_vertical_metrics, None);
    assert_eq!(identity.vertical_widths, None);
    assert_eq!(
        identity.cid_to_gid_map,
        Some(CidToGidMap::Stream(ObjectId::new(14, 0)))
    );

    let bare = &details[2];
    assert_eq!(bare.name, "F3");
    assert_eq!(bare.descendant_object, Some(ObjectId::new(11, 0)));
    assert_eq!(bare.subtype.as_deref(), Some("CIDFontType0"));
    assert_eq!(bare.base_font, None);
    assert_eq!(bare.cid_system_info, None);
    assert_eq!(bare.font_descriptor, None);
    assert_eq!(bare.default_width, None);
    assert_eq!(bare.widths, None);
    assert_eq!(bare.default_vertical_metrics, None);
    assert_eq!(bare.vertical_widths, None);
    assert_eq!(bare.cid_to_gid_map, None);
}

#[test]
fn page_cid_fonts_returns_missing_and_empty_cases() {
    let bare_page = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
    ]);
    assert!(bare_page.page_cid_fonts(0).expect("no fonts").is_empty());

    let null_fonts = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font null >> >>",
        ),
    ]);
    assert!(null_fonts.page_cid_fonts(0).expect("null fonts").is_empty());

    let empty_descendants = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts [null 5 0 R] >>"),
        String::from(
            "<< /Type /Font /Subtype /CIDFontType2 /CIDSystemInfo null /DW null /W null /DW2 null /W2 null /CIDToGIDMap null >>",
        ),
    ]);
    let details = empty_descendants.page_cid_fonts(0).expect("one descendant");
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].cid_system_info, None);
    assert_eq!(details[0].default_width, None);
    assert_eq!(details[0].widths, None);
    assert_eq!(details[0].default_vertical_metrics, None);
    assert_eq!(details[0].vertical_widths, None);
    assert_eq!(details[0].cid_to_gid_map, None);

    assert!(matches!(
        bare_page.page_cid_fonts(1),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn page_cid_fonts_refuses_malformed_fields() {
    let cases = [
        "/BaseFont (string)",
        "/CIDSystemInfo (bad)",
        "/CIDSystemInfo << /Registry (Adobe) /Ordering 5 >>",
        "/CIDSystemInfo << /Registry (Adobe) /Supplement [0] >>",
        "/FontDescriptor (bad)",
        "/DW /Large",
        "/W (bad)",
        "/W [1]",
        "/W [1 2]",
        "/W [5 4 250]",
        "/W [-1 [500]]",
        "/W [1 [500] 2]",
        "/W [1 /bad]",
        "/DW2 [880]",
        "/DW2 [880 -1000 0]",
        "/DW2 (bad)",
        "/W2 (bad)",
        "/W2 [1 [1 2]]",
        "/W2 [1 [1 2 3] 2]",
        "/W2 [5 4 -600 0 800]",
        "/W2 [1 2 -600 0]",
        "/CIDToGIDMap /Custom",
        "/CIDToGIDMap 5",
    ];
    for fields in cases {
        let document = cid_document(fields);
        let error = document
            .page_cid_fonts(0)
            .expect_err("malformed CID font fields refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{fields}: {error}"
        );
    }

    let bad_descendants = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts (bad) >>"),
    ]);
    assert!(matches!(
        bad_descendants.page_cid_fonts(0),
        Err(Error::Malformed { .. })
    ));

    let bad_fonts = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font (bad) >> >>",
        ),
    ]);
    assert!(matches!(
        bad_fonts.page_cid_fonts(0),
        Err(Error::Malformed { .. })
    ));

    let cyclic = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts 5 0 R >>"),
        String::from("5 0 R"),
    ]);
    let error = cyclic.page_cid_fonts(0).expect_err("cycle refused");
    assert!(
        matches!(error, Error::Malformed { .. })
            && error.to_string().contains("cyclic indirect reference"),
        "{error}"
    );
}

#[test]
fn page_cid_fonts_refuses_over_cap_values() {
    let mut fonts = String::from("<<");
    for index in 0..=4096 {
        fonts.push_str(&format!(" /F{index} 4 0 R"));
    }
    fonts.push_str(" >>");
    let over_fonts = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font 5 0 R >> >>",
        ),
        String::from("<< /Type /Font /Subtype /Type0 >>"),
        fonts,
    ]);
    assert!(matches!(
        over_fonts.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut descendants = String::from("<< /Type /Font /Subtype /Type0 /DescendantFonts [");
    for _ in 0..=4096 {
        descendants.push_str(" 5 0 R");
    }
    descendants.push_str(" ] >>");
    let over_descendants = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        descendants,
        String::from("<< /Type /Font /Subtype /CIDFontType2 >>"),
    ]);
    assert!(matches!(
        over_descendants.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut w_entries = String::new();
    for _ in 0..=2048 {
        w_entries.push_str("0 [1] ");
    }
    let over_w_entries = cid_document(&format!("/W [{w_entries}]"));
    assert!(matches!(
        over_w_entries.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut w_values = String::new();
    for _ in 0..4097 {
        w_values.push_str(" 1");
    }
    let over_w_array = cid_document(&format!("/W [0 [{w_values}]]"));
    assert!(matches!(
        over_w_array.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut w_total = String::new();
    for _ in 0..17 {
        w_total.push_str("0 [");
        for _ in 0..4000 {
            w_total.push_str("1 ");
        }
        w_total.push_str("] ");
    }
    let over_w_total = cid_document(&format!("/W [{w_total}]"));
    assert!(matches!(
        over_w_total.page_cid_fonts(0),
        Err(Error::TooMany { limit: 65_536, .. })
    ));

    let mut w2_entries = String::new();
    for _ in 0..=2048 {
        w2_entries.push_str("0 [1 2 3] ");
    }
    let over_w2_entries = cid_document(&format!("/W2 [{w2_entries}]"));
    assert!(matches!(
        over_w2_entries.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut w2_values = String::new();
    for _ in 0..4098 {
        w2_values.push_str(" 1");
    }
    let over_w2_array = cid_document(&format!("/W2 [0 [{w2_values}]]"));
    assert!(matches!(
        over_w2_array.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_name = format!("/{}", "B".repeat(4097));
    let over_name = cid_document(&format!("/BaseFont {long_name}"));
    assert!(matches!(
        over_name.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_text = format!("({})", "R".repeat(4097));
    let over_text = cid_document(&format!("/CIDSystemInfo << /Registry {long_text} >>"));
    assert!(matches!(
        over_text.page_cid_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}
