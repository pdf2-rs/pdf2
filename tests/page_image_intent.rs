//! Image `/Intent` rendering intent (§8.9.5 Table 87): reading and authoring.

use pdf2::{Dictionary, Document, MutableDocument, Object};

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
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

fn text(body: &str) -> Vec<u8> {
    body.as_bytes().to_vec()
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn one_page(resources: &str) -> Vec<u8> {
    pdf(&[
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        text(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Resources << {resources} >> >>"
        )),
    ])
}

fn open_page(resources: &str, content: &[u8], extra: &[Vec<u8>]) -> Document {
    let mut objects = vec![
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        text(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Contents 4 0 R /Resources << {resources} >> >>"
        )),
        stream("", content),
    ];
    objects.extend_from_slice(extra);
    open(&pdf(&objects))
}

fn resolve_object(doc: &Document, value: &Object) -> Option<Object> {
    let mut current = value.clone();
    for _ in 0..32 {
        match current {
            Object::Reference(id) => current = doc.get_object(id).ok()?,
            Object::Null => return None,
            other => return Some(other),
        }
    }
    None
}

fn xobject_map(doc: &Document, page_index: usize) -> Option<Dictionary> {
    let resources = doc.page(page_index).expect("page").resources?;
    let value = resources.get(b"XObject")?;
    match resolve_object(doc, value)? {
        Object::Dictionary(map) => Some(map),
        _ => None,
    }
}

fn image_dict(doc: &Document, page_index: usize, name: &str) -> Option<Dictionary> {
    let map = xobject_map(doc, page_index)?;
    match resolve_object(doc, map.get(name.as_bytes())?)? {
        Object::Stream(stream) => Some(stream.dict().clone()),
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

fn image_data(doc: &Document, page_index: usize, name: &str) -> Option<Vec<u8>> {
    let map = xobject_map(doc, page_index)?;
    match resolve_object(doc, map.get(name.as_bytes())?)? {
        Object::Stream(stream) => Some(stream.data().to_vec()),
        _ => None,
    }
}

fn shared_pdf() -> Vec<u8> {
    pdf(&[
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text("<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>"),
        text("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources 5 0 R >>"),
        text("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources 5 0 R >>"),
        text(
            "<< /ProcSet [/PDF /ImageC] \
             /XObject << /Im1 6 0 R /Im2 7 0 R /Form 8 0 R >> \
             /Custom << /Flag true >> >>",
        ),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /Filter /FlateDecode /KeepMe 42",
            b"\x01\x02\x03",
        ),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /Intent /Perceptual",
            b"\x04",
        ),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b"q Q"),
    ])
}

#[test]
fn reads_intents_aligned_with_page_images_including_inline() {
    let resources = "/XObject << /Im1 5 0 R /Form 6 0 R \
                    /Im2 << /Subtype /Image /Intent /AbsoluteColorimetric >> \
                    /Bad 42 /Null 7 0 R >>";
    let content = b"q /Im1 Do Q\n\
        BI /W 1 /H 1 /BPC 8 /CS /DeviceGray /Intent /Saturation ID \x00 EI\n\
        BI /W 1 /H 1 /BPC 8 /CS /DeviceGray ID \x00 EI\n";
    let doc = open_page(
        resources,
        content,
        &[
            stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 \
                 /BitsPerComponent 8 /ColorSpace /DeviceGray /Intent 8 0 R",
                b"\x00",
            ),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Intent /Perceptual",
                b"q Q",
            ),
            text("null"),
            text("/RelativeColorimetric"),
        ],
    );
    let images = doc.page_images(0).expect("images");
    let intents = doc.page_image_intents(0).expect("intents");
    assert_eq!(intents.len(), images.len());
    assert_eq!(
        intents.len(),
        4,
        "two resource images then two inline images"
    );
    for (intent, image) in intents.iter().zip(&images) {
        assert_eq!(intent.name, image.name);
        assert_eq!(intent.object, image.object);
        assert_eq!(intent.inline, image.inline);
    }
    assert_eq!(intents[0].name.as_deref(), Some("Im1"));
    assert_eq!(intents[0].intent.as_deref(), Some("RelativeColorimetric"));
    assert!(intents[0].object.is_some());
    assert!(!intents[0].inline);
    assert_eq!(intents[1].name.as_deref(), Some("Im2"));
    assert_eq!(intents[1].intent.as_deref(), Some("AbsoluteColorimetric"));
    assert!(intents[1].object.is_none());
    assert_eq!(intents[2].name, None);
    assert!(intents[2].inline);
    assert_eq!(intents[2].intent.as_deref(), Some("Saturation"));
    assert_eq!(intents[3].name, None);
    assert!(intents[3].inline);
    assert_eq!(intents[3].intent, None);

    let indirect = open_page(
        "/XObject 5 0 R",
        b"",
        &[text("<< /Im << /Subtype /Image /Intent /Perceptual >> >>")],
    );
    let intents = indirect.page_image_intents(0).expect("indirect map");
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0].intent.as_deref(), Some("Perceptual"));

    let absent = open_page("/Font << >>", b"", &[]);
    assert!(absent.page_image_intents(0).expect("absent").is_empty());
    assert!(absent.page_image_intents(1).is_err());
}

#[test]
fn treats_null_intent_as_absent_and_refuses_malformed_intents() {
    let doc = open_page(
        "/XObject << /Null << /Subtype /Image /Intent null >> \
         /Absent << /Subtype /Image >> >>",
        b"",
        &[],
    );
    let intents = doc.page_image_intents(0).expect("null is absent");
    assert_eq!(intents.len(), 2);
    assert_eq!(intents[0].intent, None);
    assert_eq!(intents[1].intent, None);

    let bad = [
        "/XObject 42",
        "/XObject << /Im << /Subtype /Image /Intent /Relative >> >>",
        "/XObject << /Im << /Subtype /Image /Intent /relativecolorimetric >> >>",
        "/XObject << /Im << /Subtype /Image /Intent /PerceptualExtra >> >>",
        "/XObject << /Im << /Subtype /Image /Intent (Perceptual) >> >>",
        "/XObject << /Im << /Subtype /Image /Intent 1 >> >>",
        "/XObject << /Im << /Subtype /Image /Intent / >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources)).page_image_intents(0).is_err(),
            "{resources}"
        );
    }
    let inline = open_page(
        "/XObject << >>",
        b"BI /W 1 /H 1 /BPC 8 /CS /DeviceGray /Intent /Bogus ID \x00 EI",
        &[],
    );
    assert!(inline.page_image_intents(0).is_err());
}

#[test]
fn set_update_clear_preserves_keys_and_page_isolation() {
    let doc = open(&shared_pdf());
    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_intent(0, "Im1", Some("RelativeColorimetric"))
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let intents0 = saved.page_image_intents(0).expect("reads page 0");
    assert_eq!(intents0.len(), 2, "the form is not an image");
    assert_eq!(intents0[0].name.as_deref(), Some("Im1"));
    assert_eq!(intents0[0].intent.as_deref(), Some("RelativeColorimetric"));
    assert_eq!(intents0[1].name.as_deref(), Some("Im2"));
    assert_eq!(intents0[1].intent.as_deref(), Some("Perceptual"));

    let intents1 = saved.page_image_intents(1).expect("reads page 1");
    assert_eq!(intents1[0].intent, None, "shared page stays unchanged");
    assert_eq!(intents1[1].intent.as_deref(), Some("Perceptual"));

    let dict = image_dict(&saved, 0, "Im1").expect("image dictionary");
    assert_eq!(
        dict.get(b"Intent"),
        Some(&Object::Name(b"RelativeColorimetric".to_vec()))
    );
    assert_eq!(dict.get(b"KeepMe"), Some(&Object::Integer(42)));
    assert_eq!(dict.get(b"Width"), Some(&Object::Integer(1)));
    assert_eq!(
        dict.get(b"Filter"),
        Some(&Object::Name(b"FlateDecode".to_vec()))
    );
    assert_eq!(
        image_data(&saved, 0, "Im1").as_deref(),
        Some(&b"\x01\x02\x03"[..])
    );
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"ProcSet").is_some());
    assert!(resources.get(b"Custom").is_some());
    let map = xobject_map(&saved, 0).expect("xobject map");
    assert!(map.get(b"Form").is_some());
    assert_eq!(
        image_dict(&saved, 0, "Form").expect("form").get(b"Subtype"),
        Some(&Object::Name(b"Form".to_vec()))
    );
    assert_eq!(
        image_data(&saved, 1, "Im1").as_deref(),
        Some(&b"\x01\x02\x03"[..])
    );

    let mut edit = MutableDocument::new(saved);
    edit.set_page_image_intent(0, "Im1", Some("Saturation"))
        .expect("updates");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        image_dict(&saved, 0, "Im1").expect("image").get(b"Intent"),
        Some(&Object::Name(b"Saturation".to_vec()))
    );
    assert_eq!(
        image_dict(&saved, 0, "Im1").expect("image").get(b"KeepMe"),
        Some(&Object::Integer(42))
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_intent(0, "Im1").expect("clears");
    let cleared_bytes = edit.save_incremental().expect("saves");
    let saved = open(&cleared_bytes);
    let dict = image_dict(&saved, 0, "Im1").expect("image resource kept");
    assert!(dict.get(b"Intent").is_none());
    assert_eq!(dict.get(b"KeepMe"), Some(&Object::Integer(42)));
    assert!(image_dict(&saved, 0, "Form").is_some());
    assert_eq!(saved.page_image_intents(1).expect("page 1")[0].intent, None);

    let mut edit = MutableDocument::new(open(&cleared_bytes));
    edit.clear_page_image_intent(0, "Im1").expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_intents(0).expect("reads")[0].intent, None);
    assert!(image_dict(&saved, 0, "Im1").is_some());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_image_intent(0, "Im1", Some("Perceptual"))
        .expect("sets");
    edit.set_page_image_intent(0, "Im1", None).expect("removes");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_intents(0).expect("reads")[0].intent, None);
    assert_eq!(
        image_dict(&saved, 0, "Im1").expect("image").get(b"KeepMe"),
        Some(&Object::Integer(42))
    );

    let before = saved.page_image_intents(0).expect("reads");
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_intent(0, "Missing")
        .expect("absent resource is a no-op");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_intents(0).expect("reads"), before);
}

#[test]
fn set_and_clear_direct_image_dictionary() {
    let doc = open(&one_page(
        "/XObject << /Im << /Subtype /Image /Width 1 /Height 1 \
         /Intent /Perceptual /Keep 3 >> >>",
    ));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_intent(0, "Im", Some("Saturation"))
        .expect("sets direct dictionary");
    let saved = open(&edit.save_incremental().expect("saves"));
    let intents = saved.page_image_intents(0).expect("reads");
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0].name.as_deref(), Some("Im"));
    assert_eq!(intents[0].intent.as_deref(), Some("Saturation"));
    let dict = image_dict(&saved, 0, "Im").expect("image");
    assert_eq!(dict.get(b"Keep"), Some(&Object::Integer(3)));
    assert_eq!(dict.get(b"Subtype"), Some(&Object::Name(b"Image".to_vec())));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_intent(0, "Im")
        .expect("clears direct dictionary");
    let saved = open(&edit.save_incremental().expect("saves"));
    let intents = saved.page_image_intents(0).expect("reads");
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0].intent, None);
    let dict = image_dict(&saved, 0, "Im").expect("image kept");
    assert_eq!(dict.get(b"Keep"), Some(&Object::Integer(3)));
    assert_eq!(dict.get(b"Subtype"), Some(&Object::Name(b"Image".to_vec())));
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page(
        "/XObject << /Im << /Subtype /Image /Intent /Perceptual /Keep 1 >> \
         /Form << /Subtype /Form >> >>",
    ));
    let before = doc.page_image_intents(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    for bad in [
        "",
        "relativecolorimetric",
        "Perceptual ",
        "Relative",
        "/Perceptual",
        "DeviceRGB",
    ] {
        assert!(
            edit.set_page_image_intent(0, "Im", Some(bad)).is_err(),
            "{bad}"
        );
    }
    assert!(
        edit.set_page_image_intent(0, "Missing", Some("Perceptual"))
            .is_err()
    );
    assert!(
        edit.set_page_image_intent(0, "Form", Some("Perceptual"))
            .is_err()
    );
    assert!(
        edit.set_page_image_intent(1, "Im", Some("Perceptual"))
            .is_err()
    );
    assert!(
        edit.set_page_image_intent(0, "", Some("Perceptual"))
            .is_err()
    );
    let long = "x".repeat(4097);
    assert!(
        edit.set_page_image_intent(0, &long, Some("Perceptual"))
            .is_err()
    );
    assert!(edit.clear_page_image_intent(0, "Form").is_err());
    assert!(edit.clear_page_image_intent(0, "").is_err());
    assert!(edit.clear_page_image_intent(1, "Im").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_intents(0).expect("reads"), before);

    for resources in ["/XObject 42", "/XObject << /Im << /Subtype /Form >> >>"] {
        let doc = open(&one_page(resources));
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_image_intent(0, "Im", Some("Perceptual"))
                .is_err(),
            "{resources}"
        );
        assert!(
            edit.clear_page_image_intent(0, "Im").is_err(),
            "{resources}"
        );
    }

    let direct = Document::open(pdf(&[
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text(
            "<< /Type /Pages /Kids [<< /Type /Page /MediaBox [0 0 100 100] \
             /Resources << /XObject << /Im << /Subtype /Image >> >> >> >>] /Count 1 >>",
        ),
    ]))
    .expect("direct page opens");
    let mut edit = MutableDocument::new(direct);
    assert!(
        edit.set_page_image_intent(0, "Im", Some("Perceptual"))
            .is_err()
    );
    assert!(edit.clear_page_image_intent(0, "Im").is_err());
}

#[test]
fn bounded_xobject_resource_map() {
    let entries = (0..=4096)
        .map(|i| format!("/I{i} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    let error = doc
        .page_image_intents(0)
        .expect_err("4097 entries exceed the cap");
    assert!(error.to_string().contains("4096"));
    let mut edit = MutableDocument::new(doc);
    assert!(
        edit.set_page_image_intent(0, "I0", Some("Perceptual"))
            .is_err()
    );
    assert!(edit.clear_page_image_intent(0, "I0").is_err());

    let entries = (0..4096)
        .map(|i| format!("/I{i} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    assert_eq!(doc.page_image_intents(0).expect("reads").len(), 4096);
    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_intent(0, "I0", Some("Perceptual"))
        .expect("existing name at the cap is editable");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.page_image_intents(0).expect("reads")[0]
            .intent
            .as_deref(),
        Some("Perceptual")
    );
}
