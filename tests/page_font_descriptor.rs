//! Page font `/FontDescriptor` detail reads: simple and composite fonts,
//! indirect descriptors, absence, malformed shapes and bounded caps.

use pdf2::{Document, Error, FontDescriptorFlags, FontDescriptorStyle, ObjectId};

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

fn stream(dict: &str, data: &str) -> String {
    format!(
        "<< /Length {} {dict} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

fn open(objects: &[String]) -> Document {
    Document::open(pdf(objects)).expect("fixture opens")
}

fn resources_page(resources: &str, extra: &[String]) -> Document {
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << {resources} >> >>"
        ),
    ];
    objects.extend_from_slice(extra);
    open(&objects)
}

fn font_page(font: &str, extra: &[String]) -> Document {
    let mut objects = vec![font.to_owned()];
    objects.extend_from_slice(extra);
    resources_page("/Font << /F1 4 0 R >>", &objects)
}

fn assert_malformed(error: Error) {
    assert!(
        matches!(error, Error::Malformed { .. }),
        "unexpected error: {error}"
    );
}

#[test]
fn reads_simple_and_composite_descriptors_in_resource_order() {
    let document = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources 4 0 R >>"),
        String::from("<< /Font 5 0 R >>"),
        String::from("<< /F1 6 0 R /T0 7 0 R /NoDescriptor 8 0 R /Null 9 0 R /Direct 10 0 R >>"),
        String::from(
            "<< /Type /Font /Subtype /TrueType /BaseFont /Simple /FontDescriptor 11 0 R >>",
        ),
        String::from(
            "<< /Type /Font /Subtype /Type0 /BaseFont /Composite /DescendantFonts [12 0 R 13 0 R] >>",
        ),
        String::from("<< /Type /Font /Subtype /Type1 /BaseFont /NoDescriptor >>"),
        String::from("null"),
        String::from(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Direct \
             /FontDescriptor << /Type /FontDescriptor /FontName /Direct >> >>",
        ),
        String::from(
            "<< /Type /FontDescriptor /FontName /Simple-Bold /FontFamily (Simple Family) \
             /FontStretch /Condensed /FontWeight 700 /Flags 458863 \
             /FontBBox [0 -200 1000 900] /ItalicAngle -12 /Ascent 900 /Descent -200 \
             /Leading 50 /CapHeight 700 /XHeight 500 /StemV 80 /StemH 20 /AvgWidth 600 \
             /MaxWidth 1000 /MissingWidth 500 /FontFile 15 0 R /FontFile2 16 0 R \
             /FontFile3 17 0 R /CharSet (/A /B) \
             /Style << /Panose [2 1 5 3 2 4 5 2 2 4] >> >>",
        ),
        String::from("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Comp1 >>"),
        String::from(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Comp2 /FontDescriptor 14 0 R >>",
        ),
        String::from(
            "<< /Type /FontDescriptor /FontName /Composite /Flags 32 \
             /FontBBox [0 0 500 500] /Style << /Panose [0 0 0 0 0 0 0 0 0 0] >> >>",
        ),
        stream("", "t1"),
        stream("", "ttf"),
        stream("", "otf"),
    ]);
    let details = document.page_font_descriptors(0).expect("descriptors");
    assert_eq!(details.len(), 3, "fonts without a descriptor are skipped");
    assert_eq!(
        details
            .iter()
            .map(|detail| detail.name.as_str())
            .collect::<Vec<_>>(),
        ["F1", "T0", "Direct"]
    );

    let simple = &details[0];
    assert_eq!(simple.object, Some(ObjectId::new(6, 0)));
    assert_eq!(simple.descriptor_object, Some(ObjectId::new(11, 0)));
    assert_eq!(simple.descendant, None);
    assert_eq!(simple.descriptor_type.as_deref(), Some("FontDescriptor"));
    assert_eq!(simple.font_name.as_deref(), Some("Simple-Bold"));
    assert_eq!(simple.font_family.as_deref(), Some("Simple Family"));
    assert_eq!(simple.font_stretch.as_deref(), Some("Condensed"));
    assert_eq!(simple.font_weight, Some(700.0));
    assert_eq!(
        simple.flags,
        Some(FontDescriptorFlags {
            raw: 458_863,
            fixed_pitch: true,
            serif: true,
            symbolic: true,
            script: true,
            nonsymbolic: true,
            italic: true,
            all_cap: true,
            small_cap: true,
            force_bold: true,
        })
    );
    assert_eq!(simple.font_bbox, Some([0.0, -200.0, 1000.0, 900.0]));
    assert_eq!(simple.italic_angle, Some(-12.0));
    assert_eq!(simple.ascent, Some(900.0));
    assert_eq!(simple.descent, Some(-200.0));
    assert_eq!(simple.leading, Some(50.0));
    assert_eq!(simple.cap_height, Some(700.0));
    assert_eq!(simple.x_height, Some(500.0));
    assert_eq!(simple.stem_v, Some(80.0));
    assert_eq!(simple.stem_h, Some(20.0));
    assert_eq!(simple.avg_width, Some(600.0));
    assert_eq!(simple.max_width, Some(1000.0));
    assert_eq!(simple.missing_width, Some(500.0));
    assert_eq!(simple.font_file, Some(ObjectId::new(15, 0)));
    assert_eq!(simple.font_file2, Some(ObjectId::new(16, 0)));
    assert_eq!(simple.font_file3, Some(ObjectId::new(17, 0)));
    assert_eq!(simple.char_set.as_deref(), Some("/A /B"));
    assert_eq!(
        simple.style,
        Some(FontDescriptorStyle {
            panose: Some([2, 1, 5, 3, 2, 4, 5, 2, 2, 4]),
        })
    );

    let composite = &details[1];
    assert_eq!(composite.object, Some(ObjectId::new(7, 0)));
    assert_eq!(composite.descriptor_object, Some(ObjectId::new(14, 0)));
    assert_eq!(
        composite.descendant,
        Some(1),
        "second descendant supplies it"
    );
    assert_eq!(composite.descriptor_type.as_deref(), Some("FontDescriptor"));
    assert_eq!(composite.font_name.as_deref(), Some("Composite"));
    assert_eq!(composite.font_family, None);
    assert_eq!(
        composite.flags,
        Some(FontDescriptorFlags::from_bits(32)),
        "nonsymbolic only"
    );
    let flags = composite.flags.unwrap();
    assert!(flags.nonsymbolic);
    assert!(!flags.serif);
    assert_eq!(composite.font_bbox, Some([0.0, 0.0, 500.0, 500.0]));
    assert_eq!(composite.italic_angle, None);
    assert_eq!(composite.font_file, None);
    assert_eq!(composite.char_set, None);
    assert_eq!(
        composite.style,
        Some(FontDescriptorStyle {
            panose: Some([0; 10]),
        })
    );

    let direct = &details[2];
    assert_eq!(direct.object, Some(ObjectId::new(10, 0)));
    assert_eq!(direct.descriptor_object, None);
    assert_eq!(direct.descendant, None);
    assert_eq!(direct.descriptor_type.as_deref(), Some("FontDescriptor"));
    assert_eq!(direct.font_name.as_deref(), Some("Direct"));
    assert_eq!(direct.flags, None);
    assert_eq!(direct.style, None);
}

#[test]
fn reads_named_simple_and_composite_descriptors_and_misses() {
    let document = resources_page(
        "/Font << /F1 4 0 R /Own 5 0 R /NoDesc 6 0 R /Null 7 0 R /BareNull null >>",
        &[
            String::from(
                "<< /Type /Font /Subtype /TrueType /BaseFont /F1 /FontDescriptor 8 0 R >>",
            ),
            String::from(
                "<< /Type /Font /Subtype /Type0 /BaseFont /Own /DescendantFonts [9 0 R] \
                 /FontDescriptor 10 0 R >>",
            ),
            String::from("<< /Type /Font /Subtype /Type1 /BaseFont /NoDesc >>"),
            String::from("null"),
            String::from("<< /Type /FontDescriptor /FontName /F1 >>"),
            String::from("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Own >>"),
            String::from("<< /FontName /Own >>"),
        ],
    );
    let details = document.page_font_descriptors(0).expect("descriptors");
    assert_eq!(details.len(), 2);
    assert_eq!(
        document
            .page_font_descriptor(0, "F1")
            .expect("named simple"),
        Some(details[0].clone())
    );
    let own = document
        .page_font_descriptor(0, "Own")
        .expect("named composite")
        .expect("own descriptor");
    assert_eq!(own.descriptor_object, Some(ObjectId::new(10, 0)));
    assert_eq!(own.descendant, None, "own descriptor wins over descendants");
    assert_eq!(own.descriptor_type, None);
    assert_eq!(own.font_name.as_deref(), Some("Own"));
    assert_eq!(own, details[1]);

    for missing in ["NoDesc", "Null", "BareNull", "Missing"] {
        assert_eq!(
            document
                .page_font_descriptor(0, missing)
                .expect("missing is not an error"),
            None,
            "{missing}"
        );
    }

    let bare = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
    ]);
    assert_eq!(bare.page_font_descriptors(0).expect("no fonts"), Vec::new());
    assert_eq!(bare.page_font_descriptor(0, "F1").expect("no fonts"), None);
    assert_malformed(bare.page_font_descriptor(1, "F1").expect_err("bad page"));
    assert_malformed(bare.page_font_descriptors(1).expect_err("bad page"));
}

#[test]
fn follows_indirect_descriptor_chains_and_indirect_fields() {
    let document = font_page(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Chain /FontDescriptor 5 0 R >>",
        &[
            String::from("6 0 R"),
            String::from(
                "<< /FontName 7 0 R /FontBBox 8 0 R /Style 9 0 R /Flags null \
                 /ItalicAngle null /FontFile 10 0 R >>",
            ),
            String::from("/ChainName"),
            String::from("[1 2 3 4]"),
            String::from("<< /Panose 11 0 R >>"),
            String::from("null"),
            String::from("[3 4 5 6 7 8 9 10 11 12]"),
        ],
    );
    let detail = document
        .page_font_descriptor(0, "F1")
        .expect("reads detail")
        .expect("has descriptor");
    assert_eq!(detail.descriptor_object, Some(ObjectId::new(6, 0)));
    assert_eq!(detail.descendant, None);
    assert_eq!(detail.font_name.as_deref(), Some("ChainName"));
    assert_eq!(detail.font_bbox, Some([1.0, 2.0, 3.0, 4.0]));
    assert_eq!(
        detail.style,
        Some(FontDescriptorStyle {
            panose: Some([3, 4, 5, 6, 7, 8, 9, 10, 11, 12]),
        })
    );
    assert_eq!(detail.flags, None);
    assert_eq!(detail.italic_angle, None);
    assert_eq!(detail.font_file, None, "null reference is absent");
}

fn descriptor_error(descriptor: &str) -> Error {
    font_page(
        &format!("<< /Type /Font /Subtype /TrueType /BaseFont /X /FontDescriptor {descriptor} >>"),
        &[],
    )
    .page_font_descriptors(0)
    .expect_err("malformed descriptor refused")
}

#[test]
fn refuses_malformed_descriptor_fields_and_shapes() {
    for descriptor in [
        "<< /Type /Font >>",
        "<< /FontStretch /Wide >>",
        "<< /FontStretch 5 >>",
        "<< /FontName (NotAName) >>",
        "<< /FontFamily /NotAString >>",
        "<< /Flags /Bold >>",
        "<< /Flags 32.0 >>",
        "<< /FontWeight (700) >>",
        "<< /ItalicAngle /Slanted >>",
        "<< /FontBBox [0 0 1] >>",
        "<< /FontBBox [0 0 1 (x)] >>",
        "<< /FontBBox 4 >>",
        "<< /FontFile2 10 >>",
        "<< /FontFile2 << >> >>",
        "<< /CharSet /Name >>",
        "<< /Style (x) >>",
        "<< /Style << /Panose [0 0 0 0 0 0 0 0 0] >> >>",
        "<< /Style << /Panose [0 0 0 0 0 0 0 0 0 256] >> >>",
    ] {
        assert_malformed(descriptor_error(descriptor));
    }

    let non_dict_descriptor = font_page(
        "<< /Type /Font /Subtype /TrueType /BaseFont /X /FontDescriptor 5 >>",
        &[],
    );
    assert_malformed(
        non_dict_descriptor
            .page_font_descriptors(0)
            .expect_err("bad descriptor"),
    );
    assert_malformed(
        non_dict_descriptor
            .page_font_descriptor(0, "F1")
            .expect_err("bad descriptor"),
    );

    let bad_font_entry = resources_page("/Font << /F1 5 >>", &[]);
    assert_malformed(
        bad_font_entry
            .page_font_descriptors(0)
            .expect_err("bad font"),
    );
    assert_malformed(
        bad_font_entry
            .page_font_descriptor(0, "F1")
            .expect_err("bad font"),
    );

    let bad_font_dir = resources_page("/Font (name)", &[]);
    assert_malformed(
        bad_font_dir
            .page_font_descriptors(0)
            .expect_err("bad fonts"),
    );
    assert_malformed(
        bad_font_dir
            .page_font_descriptor(0, "F1")
            .expect_err("bad fonts"),
    );

    let cyclic = font_page(
        "<< /Type /Font /Subtype /TrueType /BaseFont /X /FontDescriptor 5 0 R >>",
        &[String::from("5 0 R")],
    );
    assert_malformed(cyclic.page_font_descriptors(0).expect_err("cycle"));

    let mut deep_extra = Vec::new();
    for number in 5..21 {
        deep_extra.push(format!("{} 0 R", number + 1));
    }
    deep_extra.push(String::from("<< /Type /FontDescriptor /FontName /Deep >>"));
    let deep = font_page(
        "<< /Type /Font /Subtype /TrueType /BaseFont /X /FontDescriptor 5 0 R >>",
        &deep_extra,
    );
    assert_malformed(deep.page_font_descriptors(0).expect_err("deep"));
}

#[test]
fn refuses_over_cap_resources_descriptors_style_and_names() {
    let mut fonts = String::from("<<");
    for index in 0..=4096 {
        fonts.push_str(&format!(" /F{index} 4 0 R"));
    }
    fonts.push_str(" >>");
    let over_fonts = resources_page(
        "/Font 5 0 R",
        &[
            String::from("<< /Type /Font /Subtype /Type1 /BaseFont /X >>"),
            fonts,
        ],
    );
    assert!(matches!(
        over_fonts.page_font_descriptors(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(matches!(
        over_fonts.page_font_descriptor(0, "F0"),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut descendants = String::from("[");
    for _ in 0..=4096 {
        descendants.push_str(" null");
    }
    descendants.push(']');
    let over_descendants = font_page(
        &format!("<< /Type /Font /Subtype /Type0 /DescendantFonts {descendants} >>"),
        &[],
    );
    assert!(matches!(
        over_descendants.page_font_descriptors(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut descriptor = String::from("<< /Type /FontDescriptor");
    for index in 0..=4095 {
        descriptor.push_str(&format!(" /K{index} null"));
    }
    descriptor.push_str(" >>");
    let over_descriptor = font_page(
        &format!("<< /Type /Font /Subtype /TrueType /BaseFont /X /FontDescriptor {descriptor} >>"),
        &[],
    );
    assert!(matches!(
        over_descriptor.page_font_descriptors(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut style = String::from("<< /Panose [0 0 0 0 0 0 0 0 0 0]");
    for index in 0..=4095 {
        style.push_str(&format!(" /K{index} null"));
    }
    style.push_str(" >>");
    let over_style = font_page(
        &format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /X /FontDescriptor << /Style {style} >> >>"
        ),
        &[],
    );
    assert!(matches!(
        over_style.page_font_descriptors(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_name = "A".repeat(4097);
    let long_resource = resources_page(
        &format!("/Font << /{long_name} 4 0 R >>"),
        &[String::from(
            "<< /Type /Font /Subtype /TrueType /BaseFont /X \
             /FontDescriptor << /Type /FontDescriptor /FontName /X >> >>",
        )],
    );
    assert!(matches!(
        long_resource.page_font_descriptors(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(matches!(
        long_resource.page_font_descriptor(0, &long_name),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_text = "a".repeat(4097);
    let long_string = font_page(
        &format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /X \
             /FontDescriptor << /FontFamily ({long_text}) >> >>"
        ),
        &[],
    );
    assert!(matches!(
        long_string.page_font_descriptors(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_font_name = "N".repeat(4097);
    let long_name_field = font_page(
        &format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /X \
             /FontDescriptor << /FontName /{long_font_name} >> >>"
        ),
        &[],
    );
    assert!(matches!(
        long_name_field.page_font_descriptors(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}
