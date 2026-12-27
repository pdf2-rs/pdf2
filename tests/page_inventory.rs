//! Structured page image and font inventory: resources, inline images,
//! absence and bounded refusals.

use pdf2::{Document, Error, ObjectId};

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

fn page_with(resource_entries: &str, content: &str) -> Document {
    open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << {resource_entries} >> /Contents 4 0 R >>"
        ),
        stream("", content.as_bytes()),
    ])
}

#[test]
fn page_images_reads_resource_and_inline_images() {
    let content = b"q /Im1 Do Q\nBI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID abcdef EI\n";
    let document = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources 8 0 R >>",
        ),
        stream("", content),
        stream(
            "/Type /XObject /Subtype /Image /Width 4 /Height 3 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode /DecodeParms << /Predictor 15 >> /Interpolate true /SMask 6 0 R /Mask [0 0 0 0 0 0]",
            b"image",
        ),
        stream(
            "/Type /XObject /Subtype /Image /Width 4 /Height 3 /ColorSpace /DeviceGray",
            b"mask",
        ),
        String::from("<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] >>"),
        String::from("<< /XObject 9 0 R >>"),
        String::from(
            "<< /Im1 5 0 R /Fm1 7 0 R /Im2 << /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace [/Indexed /DeviceRGB 1 <000000FFFFFF>] >> >>",
        ),
    ]);

    let images = document.page_images(0).expect("images");
    assert_eq!(images.len(), 3, "two resources then one inline image");
    assert_eq!(images[0].name.as_deref(), Some("Im1"));
    assert_eq!(images[0].object, Some(ObjectId::new(5, 0)));
    assert!(!images[0].inline);
    assert_eq!(images[0].width, Some(4));
    assert_eq!(images[0].height, Some(3));
    assert_eq!(images[0].bits_per_component, Some(8));
    assert_eq!(images[0].color_space.as_deref(), Some("DeviceRGB"));
    assert_eq!(images[0].filters, ["FlateDecode"]);
    assert_eq!(images[0].mask.as_deref(), Some("softMask+colorKey"));
    assert_eq!(images[0].predictor, Some(15));
    assert!(images[0].interpolate);

    assert_eq!(images[1].name.as_deref(), Some("Im2"));
    assert_eq!(images[1].object, None);
    assert!(!images[1].inline);
    assert_eq!(images[1].width, Some(1));
    assert_eq!(images[1].height, Some(1));
    assert_eq!(images[1].color_space.as_deref(), Some("Indexed(DeviceRGB)"));
    assert!(images[1].filters.is_empty());
    assert_eq!(images[1].mask, None);
    assert!(!images[1].interpolate);

    assert_eq!(images[2].name, None);
    assert_eq!(images[2].object, None);
    assert!(images[2].inline);
    assert_eq!(images[2].width, Some(2));
    assert_eq!(images[2].height, Some(2));
    assert_eq!(images[2].bits_per_component, Some(8));
    assert_eq!(images[2].color_space.as_deref(), Some("DeviceRGB"));
    assert_eq!(images[2].filters, ["FlateDecode"]);
    assert_eq!(images[2].mask, None);
    assert!(!images[2].interpolate);

    let inventory = document.page_inventory(0).expect("inventory");
    assert_eq!(inventory.images, images);
    assert!(inventory.fonts.is_empty());
}

#[test]
fn page_fonts_summarizes_simple_and_composite_fonts() {
    let document = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R >> >> >>",
        ),
        String::from(
            "<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /A /B] >> /ToUnicode 7 0 R /FirstChar 65 /LastChar 66 /Widths [600 500] /FontDescriptor 8 0 R >>",
        ),
        String::from(
            "<< /Type /Font /Subtype /Type0 /BaseFont /NotoSansCJK /Encoding /Identity-H /DescendantFonts [9 0 R] >>",
        ),
        String::from(
            "<< /Type /Font /Subtype /Type3 /BaseFont /Glyph /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 32 /Widths [500] >>",
        ),
        stream("", b""),
        String::from(
            "<< /Type /FontDescriptor /FontName /Helvetica /MissingWidth 500 /FontFile2 10 0 R >>",
        ),
        String::from(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /NotoSansCJK /DW 1000 /W [1 [500 600] 5 7 250] /FontDescriptor 11 0 R >>",
        ),
        stream("", b"ttf"),
        String::from(
            "<< /Type /FontDescriptor /FontName /NotoSansCJK /MissingWidth 900 /FontFile3 12 0 R >>",
        ),
        stream("/Subtype /OpenType", b"otf"),
    ]);

    let fonts = document.page_fonts(0).expect("fonts");
    assert_eq!(fonts.len(), 3);

    let simple = &fonts[0];
    assert_eq!(simple.name, "F1");
    assert_eq!(simple.object, Some(ObjectId::new(4, 0)));
    assert_eq!(simple.subtype.as_deref(), Some("TrueType"));
    assert_eq!(simple.base_font.as_deref(), Some("Helvetica"));
    assert_eq!(
        simple.encoding.as_deref(),
        Some("WinAnsiEncoding (3 differences)")
    );
    assert_eq!(simple.embedded.as_deref(), Some("TrueType"));
    assert!(simple.to_unicode);
    assert_eq!(simple.widths, Some(2));
    assert_eq!(simple.default_width, Some(500));
    assert_eq!(simple.first_char, Some(65));
    assert_eq!(simple.last_char, Some(66));
    assert!(simple.descendants.is_empty());

    let composite = &fonts[1];
    assert_eq!(composite.name, "F2");
    assert_eq!(composite.subtype.as_deref(), Some("Type0"));
    assert_eq!(composite.base_font.as_deref(), Some("NotoSansCJK"));
    assert_eq!(composite.encoding.as_deref(), Some("Identity-H"));
    assert_eq!(composite.embedded.as_deref(), Some("OpenType"));
    assert_eq!(composite.widths, Some(5));
    assert_eq!(composite.default_width, Some(1000));
    assert_eq!(composite.descendants.len(), 1);
    let descendant = &composite.descendants[0];
    assert_eq!(descendant.object, Some(ObjectId::new(9, 0)));
    assert_eq!(descendant.subtype.as_deref(), Some("CIDFontType2"));
    assert_eq!(descendant.base_font.as_deref(), Some("NotoSansCJK"));
    assert_eq!(descendant.embedded.as_deref(), Some("OpenType"));
    assert_eq!(descendant.widths, Some(5));
    assert_eq!(descendant.default_width, Some(1000));

    let type3 = &fonts[2];
    assert_eq!(type3.name, "F3");
    assert_eq!(type3.subtype.as_deref(), Some("Type3"));
    assert_eq!(type3.embedded.as_deref(), Some("Type3"));
    assert_eq!(type3.widths, Some(1));
    assert_eq!(type3.default_width, None);
    assert!(!type3.to_unicode);

    let inventory = document.page_inventory(0).expect("inventory");
    assert_eq!(inventory.fonts, fonts);
    assert!(inventory.images.is_empty());
}

#[test]
fn page_inventory_returns_empty_lists_when_resources_or_entries_are_absent() {
    let document = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
    ]);
    assert!(document.page_images(0).expect("images").is_empty());
    assert!(document.page_fonts(0).expect("fonts").is_empty());
    let inventory = document.page_inventory(0).expect("inventory");
    assert!(inventory.images.is_empty());
    assert!(inventory.fonts.is_empty());

    let empty = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject null /Font null >> >>",
        ),
    ]);
    assert!(empty.page_images(0).expect("images").is_empty());
    assert!(empty.page_fonts(0).expect("fonts").is_empty());
}

#[test]
fn page_inventory_refuses_malformed_resources() {
    let bad_xobjects = page_with("/XObject [1 2]", "");
    assert!(matches!(
        bad_xobjects.page_images(0),
        Err(Error::Malformed { .. })
    ));
    let bad_fonts = page_with("/Font (name)", "");
    assert!(matches!(
        bad_fonts.page_fonts(0),
        Err(Error::Malformed { .. })
    ));
    let bad_font_entry = page_with("/Font << /F1 5 >>", "");
    assert!(matches!(
        bad_font_entry.page_fonts(0),
        Err(Error::Malformed { .. })
    ));
    let bad_filter = page_with(
        "/XObject << /Im1 << /Type /XObject /Subtype /Image /Filter 7 >> >>",
        "",
    );
    assert!(matches!(
        bad_filter.page_images(0),
        Err(Error::Malformed { .. })
    ));
    let bad_inline = page_with("", "BI /W 2 /H 2 ID abc");
    assert!(matches!(
        bad_inline.page_images(0),
        Err(Error::Malformed { .. })
    ));
    let document = page_with("", "");
    assert!(matches!(
        document.page_images(1),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        document.page_fonts(1),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        document.page_inventory(1),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn page_images_summarizes_small_devicen_and_refuses_over_cap_colourants() {
    let small = page_with(
        "/XObject << /Im1 << /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace [/DeviceN [/C0 /C1] /DeviceRGB 5 0 R] >> >>",
        "",
    );
    let images = small.page_images(0).expect("images");
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].color_space.as_deref(), Some("DeviceN(C0,C1)"));

    let long_name = format!("/{}", "C".repeat(4095));
    let mut colourants = String::from("[");
    for _ in 0..=32 {
        colourants.push_str(" 5 0 R");
    }
    colourants.push(']');
    let over_cap = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject << /Im1 << /Type /XObject /Subtype /Image /ColorSpace [/DeviceN {colourants} /DeviceRGB 5 0 R] >> >> >> >>"
        ),
        stream("", b""),
        long_name,
    ]);
    let error = over_cap
        .page_images(0)
        .expect_err("over-cap colourants refused");
    assert!(
        matches!(error, Error::TooMany { limit: 32, .. }) && error.to_string().contains("/DeviceN"),
        "{error}"
    );

    let over_cap_cyclic = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject << /Im1 << /Type /XObject /Subtype /Image /ColorSpace [/DeviceN {colourants} /DeviceRGB 5 0 R] >> >> >> >>"
        ),
        stream("", b""),
        String::from("5 0 R"),
    ]);
    assert!(matches!(
        over_cap_cyclic.page_images(0),
        Err(Error::TooMany { limit: 32, .. })
    ));
}

#[test]
fn page_inventory_refuses_cycles_and_over_cap_resources() {
    let cyclic = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font 5 0 R >> >>",
        ),
        stream("", b""),
        String::from("5 0 R"),
    ]);
    let error = cyclic.page_fonts(0).expect_err("cycle refused");
    assert!(
        matches!(error, Error::Malformed { .. })
            && error.to_string().contains("cyclic indirect reference"),
        "{error}"
    );

    let mut xobjects = String::from("<<");
    for index in 0..=4096 {
        xobjects.push_str(&format!(" /I{index} 5 0 R"));
    }
    xobjects.push_str(" >>");
    let over_xobjects = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject 5 0 R >> >>",
        ),
        stream("", b""),
        xobjects,
    ]);
    assert!(matches!(
        over_xobjects.page_images(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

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
        stream("", b""),
        fonts,
    ]);
    assert!(matches!(
        over_fonts.page_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut filters = String::from("<< /Type /XObject /Subtype /Image /Filter [");
    for _ in 0..=4096 {
        filters.push_str(" /Fl");
    }
    filters.push_str(" ] >>");
    let over_filters = page_with(&format!("/XObject << /Im1 {filters} >>"), "");
    assert!(matches!(
        over_filters.page_images(0),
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
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        stream("", b""),
        descendants,
    ]);
    assert!(matches!(
        over_descendants.page_fonts(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}
