//! AcroForm `/DR` default resources read and authoring tests (§12.7.2,
//! Table 218).

use pdf2::{Document, Error, MutableDocument, Object, ObjectId};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

/// A form with `/DR /Font` (`Helv` and `Custom`) and `/DR /ColorSpace`.
fn with_resources() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [5 0 R] >>".into(),
        "<< /Fields [5 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R /Custom 7 0 R >> /ColorSpace << /CS0 [/CalRGB << /WhitePoint [1 1 1] >>] >> >> >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [20 20 200 50] /P 3 0 R /DA (/Custom 12 Tf 0 g) >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding << /BaseEncoding /MacRomanEncoding >> >>".into(),
    ])
}

#[test]
fn default_resources_read_font_aliases_and_colour_space_names() {
    let document = Document::open(with_resources()).expect("opens");
    let resources = document.form_default_resources().expect("resources");
    assert_eq!(resources.fonts.len(), 2);
    let helv = &resources.fonts[0];
    assert_eq!(helv.alias, "Helv");
    assert_eq!(helv.object_id, Some(ObjectId::new(6, 0)));
    assert_eq!(helv.subtype.as_deref(), Some("Type1"));
    assert_eq!(helv.base_font.as_deref(), Some("Helvetica"));
    assert_eq!(helv.encoding.as_deref(), Some("WinAnsiEncoding"));
    let custom = &resources.fonts[1];
    assert_eq!(custom.alias, "Custom");
    assert_eq!(custom.object_id, Some(ObjectId::new(7, 0)));
    assert_eq!(custom.subtype.as_deref(), Some("Type1"));
    assert_eq!(custom.base_font.as_deref(), Some("Courier"));
    assert_eq!(custom.encoding.as_deref(), Some("MacRomanEncoding"));
    assert_eq!(resources.color_spaces, vec!["CS0"]);

    let plain = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
    ]);
    let document = Document::open(plain).expect("plain opens");
    let resources = document.form_default_resources().expect("empty resources");
    assert!(resources.fonts.is_empty());
    assert!(resources.color_spaces.is_empty());
}

#[test]
fn authoring_font_aliases_preserves_other_resources_and_removes_cleanly() {
    let mut edit = MutableDocument::new(Document::open(with_resources()).expect("opens"));
    edit.set_form_default_font_alias("Body", "Times-Roman")
        .expect("author alias");
    edit.set_form_default_font_alias_reference("CourierRef", ObjectId::new(7, 0))
        .expect("author reference");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    let resources = document.form_default_resources().expect("resources");
    let aliases: Vec<&str> = resources.fonts.iter().map(|f| f.alias.as_str()).collect();
    assert_eq!(aliases, vec!["Helv", "Custom", "Body", "CourierRef"]);
    assert_eq!(resources.color_spaces, vec!["CS0"]);
    assert_eq!(
        document.form_default_appearance().expect("da").as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
    let body = resources
        .fonts
        .iter()
        .find(|font| font.alias == "Body")
        .expect("Body");
    assert_eq!(body.object_id, None);
    assert_eq!(body.subtype.as_deref(), Some("Type1"));
    assert_eq!(body.base_font.as_deref(), Some("Times-Roman"));
    assert_eq!(body.encoding.as_deref(), Some("WinAnsiEncoding"));
    let reference = resources
        .fonts
        .iter()
        .find(|font| font.alias == "CourierRef")
        .expect("CourierRef");
    assert_eq!(reference.object_id, Some(ObjectId::new(7, 0)));
    assert_eq!(reference.base_font.as_deref(), Some("Courier"));

    let mut remove = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    remove
        .remove_form_default_font_alias("Custom")
        .expect("remove alias");
    remove
        .remove_form_default_font_alias("Missing")
        .expect("removing an absent alias is a no-op");
    let saved = remove.save_incremental().expect("save removal");
    let document = Document::open(saved).expect("reopen after removal");
    let resources = document.form_default_resources().expect("resources");
    let aliases: Vec<&str> = resources.fonts.iter().map(|f| f.alias.as_str()).collect();
    assert_eq!(aliases, vec!["Helv", "Body", "CourierRef"]);
    assert_eq!(resources.color_spaces, vec!["CS0"]);
    assert_eq!(
        document.form_default_appearance().expect("da").as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
}

#[test]
fn authored_alias_resolves_in_generated_da_appearance() {
    let mut edit = MutableDocument::new(Document::open(with_resources()).expect("opens"));
    edit.set_form_default_font_alias("Body", "Courier")
        .expect("author alias");
    edit.set_field_default_appearance("Name", Some("/Body 14 Tf 0 g"))
        .expect("set da");
    edit.set_text("Name", "Ada", None).expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    let field = pdf2::field(&document, "Name")
        .expect("lookup")
        .expect("field");
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    let Some(Object::Reference(stream_id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let Object::Stream(stream) = document.get_object(*stream_id).expect("stream") else {
        panic!("expected stream");
    };
    let content = String::from_utf8_lossy(stream.data());
    assert!(content.contains("/Body 14 Tf 0 g"), "{content}");
    assert!(content.contains("(Ada) Tj"), "{content}");
    let resources = stream
        .dict()
        .get(b"Resources")
        .and_then(Object::as_dict)
        .expect("/Resources");
    let fonts = resources
        .get(b"Font")
        .and_then(Object::as_dict)
        .expect("/Font");
    let body = fonts.get(b"Body").expect("Body resource");
    let font = match body {
        Object::Reference(id) => document.get_object(*id).expect("font"),
        other => other.clone(),
    };
    let Object::Dictionary(font) = font else {
        panic!("expected font dictionary");
    };
    assert_eq!(
        font.get(b"BaseFont").and_then(Object::as_name),
        Some(b"Courier".as_slice())
    );
}

#[test]
fn alias_refusals_include_empty_unknown_standard_and_non_font_references() {
    let mut edit = MutableDocument::new(Document::open(with_resources()).expect("opens"));
    assert!(edit.set_form_default_font_alias("", "Helvetica").is_err());
    assert!(
        edit.set_form_default_font_alias("Bad Name", "Helvetica")
            .is_err()
    );
    assert!(
        edit.set_form_default_font_alias("Body", "Comic-Sans")
            .is_err()
    );
    // Object 3 is the page, not a font dictionary.
    assert!(
        edit.set_form_default_font_alias_reference("Body", ObjectId::new(3, 0))
            .is_err()
    );
    assert!(
        edit.set_form_default_font_alias_reference("Body", ObjectId::new(99, 0))
            .is_err()
    );
    edit.set_form_default_font_alias("Body", "Courier")
        .expect("first Body alias");
    assert!(
        edit.set_form_default_font_alias("Body", "Helvetica")
            .is_err()
    );
    assert!(
        edit.set_form_default_font_alias_reference("Body", ObjectId::new(7, 0))
            .is_err()
    );
    assert!(edit.set_form_default_font_alias("Helv", "Courier").is_err());
    // The failed calls left `/DR /Font` unchanged.
    let resources = edit.base().form_default_resources().expect("resources");
    let aliases: Vec<&str> = resources.fonts.iter().map(|f| f.alias.as_str()).collect();
    assert_eq!(aliases, vec!["Helv", "Custom"]);
}

#[test]
fn malformed_default_resources_are_refused() {
    let cases = [
        "<< /Fields [] /DR 42 >>",
        "<< /Fields [] /DR << /Font 42 >> >>",
        "<< /Fields [] /DR << /ColorSpace 42 >> >>",
        "<< /Fields [] /DR << /Font << / 5 0 R >> >> >>",
        "<< /Fields [] /DR << /Font << /Bad 4 0 R >> >> >>",
    ];
    for acro in cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
            acro.into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".into(),
        ]);
        let document = Document::open(pdf).expect("opens");
        assert!(
            document.form_default_resources().is_err(),
            "expected refusal for {acro}"
        );
    }

    let malformed = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Fields [] /DR 42 >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(malformed).expect("opens"));
    assert!(
        edit.set_form_default_font_alias("Body", "Helvetica")
            .is_err()
    );
    let catalog = edit.base().catalog().expect("catalog");
    let acro = match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
        Some(Object::Reference(id)) => edit.base().get_object(*id).expect("acro"),
        other => panic!("/AcroForm is {other:?}"),
    };
    assert_eq!(
        acro.as_dict().and_then(|dict| dict.get(b"DR")),
        Some(&Object::Integer(42)),
        "a refused alias leaves the malformed /DR untouched"
    );
}

#[test]
fn builder_authors_and_removes_aliases_including_encrypted_documents() {
    let mut builder = Document::new();
    builder
        .set_form_default_font_alias("Body", "Courier")
        .expect("builder alias");
    let font_object = builder.add_object(Object::Dictionary({
        let mut dict = pdf2::Dictionary::new();
        dict.insert("Type", Object::name("Font"));
        dict.insert("Subtype", Object::name("Type1"));
        dict.insert("BaseFont", Object::name("Times-Bold"));
        dict
    }));
    builder
        .set_form_default_font_alias_reference("Bold", ObjectId::new(font_object, 0))
        .expect("builder reference");
    let saved = builder.save().expect("save");
    let document = Document::open(saved).expect("open");
    let resources = document.form_default_resources().expect("resources");
    let aliases: Vec<&str> = resources.fonts.iter().map(|f| f.alias.as_str()).collect();
    assert_eq!(aliases, vec!["Body", "Bold"]);
    assert_eq!(resources.fonts[0].base_font.as_deref(), Some("Courier"));
    assert_eq!(
        resources.fonts[1].object_id,
        Some(ObjectId::new(font_object, 0))
    );
    let mut remove = builder;
    remove
        .remove_form_default_font_alias("Body")
        .expect("builder remove");
    remove
        .remove_form_default_font_alias("Body")
        .expect("absent remove is a no-op");
    let saved = remove.save().expect("save removal");
    let document = Document::open(saved).expect("open removal");
    let resources = document.form_default_resources().expect("resources");
    let aliases: Vec<&str> = resources.fonts.iter().map(|f| f.alias.as_str()).collect();
    assert_eq!(aliases, vec!["Bold"]);

    let mut encrypted = Document::new();
    encrypted
        .set_form_default_font_alias("Body", "Helvetica")
        .expect("alias before encryption");
    encrypted.encrypt(b"pw", b"owner", -4);
    let saved = encrypted.save().expect("encrypted save");
    let document = Document::open_with_password(saved, b"pw").expect("open encrypted");
    let resources = document.form_default_resources().expect("resources");
    assert_eq!(resources.fonts.len(), 1);
    assert_eq!(resources.fonts[0].alias, "Body");
    assert_eq!(resources.fonts[0].base_font.as_deref(), Some("Helvetica"));

    let mut bad = Document::new();
    let page = bad.add_object(Object::Dictionary({
        let mut dict = pdf2::Dictionary::new();
        dict.insert("Type", Object::name("Page"));
        dict
    }));
    assert!(
        bad.set_form_default_font_alias_reference("Body", ObjectId::new(page, 0))
            .is_err()
    );
    assert!(bad.set_form_default_font_alias("", "Helvetica").is_err());
    assert!(bad.set_form_default_font_alias("Body", "Unknown").is_err());
    bad.set_form_default_font_alias("Body", "Helvetica")
        .expect("first builder alias");
    assert!(bad.set_form_default_font_alias("Body", "Courier").is_err());
}

#[test]
fn chained_colour_space_and_font_aliases_resolve_identically() {
    let document = Document::open(build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
        "<< /Fields [] /DR << /Font << /Chained 5 0 R >> /ColorSpace << /CSChain 8 0 R >> >> >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "6 0 R".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding 7 0 R >> >>".into(),
        "/MacRomanEncoding".into(),
        "9 0 R".into(),
        "/DeviceRGB".into(),
    ]))
    .expect("opens");
    let resources = document.form_default_resources().expect("resources");
    assert_eq!(resources.color_spaces, vec!["CSChain"]);
    assert_eq!(resources.fonts.len(), 1);
    let font = &resources.fonts[0];
    assert_eq!(font.alias, "Chained");
    assert_eq!(font.object_id, Some(ObjectId::new(5, 0)));
    assert_eq!(font.subtype.as_deref(), Some("Type1"));
    assert_eq!(font.base_font.as_deref(), Some("Helvetica"));
    assert_eq!(font.encoding.as_deref(), Some("MacRomanEncoding"));
}

#[test]
fn cyclic_and_deep_alias_chains_are_refused_without_hanging() {
    fn color_pdf(links: usize) -> Vec<u8> {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
            "<< /Fields [] /DR << /ColorSpace << /CS 5 0 R >> >> >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        ];
        for index in 0..links {
            let id = 5 + index;
            if index + 1 < links {
                objects.push(format!("{} 0 R", id + 1));
            } else {
                objects.push("/DeviceRGB".into());
            }
        }
        build_pdf(&objects)
    }

    // Thirty-one fetches reach the terminal and succeed; thirty-two keep the
    // existing too-deep refusal.
    let ok = Document::open(color_pdf(31)).expect("opens");
    assert_eq!(
        ok.form_default_resources().expect("31 hops").color_spaces,
        vec!["CS"]
    );
    let deep = Document::open(color_pdf(32)).expect("opens");
    match deep.form_default_resources() {
        Err(Error::Malformed { what, .. }) => {
            assert_eq!(what, "an indirect reference chain is too deep");
        }
        other => panic!("expected depth refusal, got {other:?}"),
    }

    for dr in ["/Font << /Loop 5 0 R >>", "/ColorSpace << /CS 5 0 R >>"] {
        let cycle = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
            format!("<< /Fields [] /DR << {dr} >> >>"),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
            "6 0 R".into(),
            "5 0 R".into(),
        ]);
        let document = Document::open(cycle).expect("opens");
        match document.form_default_resources() {
            Err(Error::Malformed { what, .. }) => {
                assert!(what.contains("cycle"), "{what}");
            }
            other => panic!("expected cycle refusal for {dr}, got {other:?}"),
        }
    }

    let missing = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
        "<< /Fields [] /DR << /ColorSpace << /CS 99 0 R >> >> >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]);
    let document = Document::open(missing).expect("opens");
    match document.form_default_resources() {
        Err(Error::Malformed { what, .. }) => {
            assert!(what.contains("cross-reference"), "{what}");
        }
        other => panic!("expected missing-object refusal, got {other:?}"),
    }
}

#[test]
fn many_aliases_share_large_colour_space_and_font_objects() {
    let entries = 4096;
    let array = format!("[{}]", "0 ".repeat(200_000));
    let widths = format!("[{}]", "0 ".repeat(200_000));
    let mut font_aliases = String::new();
    let mut colour_aliases = String::new();
    for index in 0..entries {
        font_aliases.push_str(&format!("/F{index} 6 0 R "));
        colour_aliases.push_str(&format!("/CS{index} 5 0 R "));
    }
    let document = Document::open(build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
        format!(
            "<< /Fields [] /DR << /Font << {font_aliases}>> /ColorSpace << {colour_aliases}>> >> >>"
        ),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        array,
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Widths {widths} >>"),
    ]))
    .expect("opens");
    let resources = document.form_default_resources().expect("resources");
    assert_eq!(resources.color_spaces.len(), entries);
    assert_eq!(resources.color_spaces[0], "CS0");
    assert_eq!(
        resources.color_spaces[entries - 1],
        format!("CS{}", entries - 1)
    );
    assert_eq!(resources.fonts.len(), entries);
    assert_eq!(resources.fonts[0].alias, "F0");
    let last = &resources.fonts[entries - 1];
    assert_eq!(last.alias, format!("F{}", entries - 1));
    assert_eq!(last.object_id, Some(ObjectId::new(6, 0)));
    assert_eq!(last.subtype.as_deref(), Some("Type1"));
    assert_eq!(last.base_font.as_deref(), Some("Helvetica"));
}
