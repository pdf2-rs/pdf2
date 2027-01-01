//! Image object dictionary entry authoring (§8.9.5 Table 87).

use pdf2::{Dictionary, Document, ImageObjectEntries, ImageObjectMask, MutableDocument, Object};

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
             /ColorSpace /DeviceGray /Filter /FlateDecode /Decode [0 1] \
             /ImageMask false /Interpolate false /Mask [0 1] /Intent /Perceptual \
             /KeepMe 42",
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
fn set_update_clear_preserves_keys_and_page_isolation() {
    let doc = open(&shared_pdf());
    let before = doc.page_image_object_details(0).expect("reads");
    assert_eq!(before.len(), 2, "the form is not an image");
    assert_eq!(before[0].decode, Some(vec![0.0, 1.0]));
    assert!(!before[0].image_mask);
    assert!(!before[0].interpolate);
    assert_eq!(
        before[0].mask,
        Some(ImageObjectMask::ColorKey(vec![0.0, 1.0]))
    );
    assert_eq!(before[0].intent.as_deref(), Some("Perceptual"));

    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_object_entries(
        0,
        "Im1",
        &ImageObjectEntries {
            decode: Some(vec![1.0, 0.0, 0.0, 1.0]),
            image_mask: Some(true),
            interpolate: Some(true),
        },
    )
    .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let details0 = saved.page_image_object_details(0).expect("reads page 0");
    assert_eq!(details0[0].decode, Some(vec![1.0, 0.0, 0.0, 1.0]));
    assert!(details0[0].image_mask);
    assert!(details0[0].interpolate);
    assert_eq!(
        details0[0].intent.as_deref(),
        Some("Perceptual"),
        "unrelated /Intent kept"
    );
    assert_eq!(
        details0[0].mask,
        Some(ImageObjectMask::ColorKey(vec![0.0, 1.0]))
    );
    assert_eq!(details0[1].decode, None);
    assert_eq!(details0[1].intent.as_deref(), Some("Perceptual"));

    let details1 = saved.page_image_object_details(1).expect("reads page 1");
    assert_eq!(
        details1[0].decode,
        Some(vec![0.0, 1.0]),
        "shared page stays unchanged"
    );
    assert!(!details1[0].image_mask);
    assert!(!details1[0].interpolate);

    let dict = image_dict(&saved, 0, "Im1").expect("image dictionary");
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
    assert_eq!(
        image_data(&saved, 1, "Im1").as_deref(),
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

    let mut edit = MutableDocument::new(saved);
    edit.set_page_image_object_entries(
        0,
        "Im1",
        &ImageObjectEntries {
            decode: Some(vec![0.5, 0.25]),
            image_mask: None,
            interpolate: None,
        },
    )
    .expect("updates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let details = saved.page_image_object_details(0).expect("reads");
    assert_eq!(details[0].decode, Some(vec![0.5, 0.25]));
    assert!(!details[0].image_mask);
    assert!(!details[0].interpolate);
    assert_eq!(details[0].intent.as_deref(), Some("Perceptual"));
    let dict = image_dict(&saved, 0, "Im1").expect("image");
    assert!(dict.get(b"ImageMask").is_none());
    assert!(dict.get(b"Interpolate").is_none());
    assert_eq!(dict.get(b"KeepMe"), Some(&Object::Integer(42)));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_object_entries(0, "Im1")
        .expect("clears");
    let cleared_bytes = edit.save_incremental().expect("saves");
    let saved = open(&cleared_bytes);
    let details = saved.page_image_object_details(0).expect("reads");
    assert_eq!(details[0].decode, None);
    assert!(!details[0].image_mask);
    assert!(!details[0].interpolate);
    assert_eq!(details[0].intent.as_deref(), Some("Perceptual"));
    let dict = image_dict(&saved, 0, "Im1").expect("image resource kept");
    assert!(dict.get(b"Decode").is_none());
    assert_eq!(dict.get(b"KeepMe"), Some(&Object::Integer(42)));
    assert!(image_dict(&saved, 0, "Form").is_some());
    let shared = saved.page_image_object_details(1).expect("page 1");
    assert_eq!(shared[0].decode, Some(vec![0.0, 1.0]));

    let mut edit = MutableDocument::new(open(&cleared_bytes));
    edit.clear_page_image_object_entries(0, "Im1")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_object_details(0).expect("reads"), details);
    assert!(image_dict(&saved, 0, "Im1").is_some());

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_object_entries(0, "Missing")
        .expect("absent resource is a no-op");
    edit.set_page_image_object_entries(0, "Im1", &ImageObjectEntries::default())
        .expect("default entries are a no-op");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_object_details(0).expect("reads"), details);
}

#[test]
fn set_and_clear_direct_image_dictionary() {
    let doc = open(&one_page(
        "/XObject << /Im << /Subtype /Image /Width 1 /Height 1 \
         /Interpolate false /Keep 3 >> >>",
    ));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_object_entries(
        0,
        "Im",
        &ImageObjectEntries {
            decode: Some(vec![0.0, 1.0]),
            image_mask: Some(false),
            interpolate: Some(true),
        },
    )
    .expect("sets direct dictionary");
    let saved = open(&edit.save_incremental().expect("saves"));
    let details = saved.page_image_object_details(0).expect("reads");
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].name.as_deref(), Some("Im"));
    assert_eq!(details[0].decode, Some(vec![0.0, 1.0]));
    assert!(!details[0].image_mask);
    assert!(details[0].interpolate);
    let dict = image_dict(&saved, 0, "Im").expect("image");
    assert_eq!(dict.get(b"Keep"), Some(&Object::Integer(3)));
    assert_eq!(dict.get(b"Subtype"), Some(&Object::Name(b"Image".to_vec())));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_object_entries(0, "Im")
        .expect("clears direct dictionary");
    let saved = open(&edit.save_incremental().expect("saves"));
    let details = saved.page_image_object_details(0).expect("reads");
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].decode, None);
    assert!(!details[0].image_mask);
    assert!(!details[0].interpolate);
    let dict = image_dict(&saved, 0, "Im").expect("image kept");
    assert_eq!(dict.get(b"Keep"), Some(&Object::Integer(3)));
    assert_eq!(dict.get(b"Subtype"), Some(&Object::Name(b"Image".to_vec())));
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page(
        "/XObject << /Im << /Subtype /Image /Interpolate false /Keep 1 >> \
         /Form << /Subtype /Form >> >>",
    ));
    let before = doc.page_image_object_details(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    let long = "x".repeat(4097);
    let too_many = vec![0.0; 65];
    for entries in [
        ImageObjectEntries {
            decode: Some(Vec::new()),
            ..ImageObjectEntries::default()
        },
        ImageObjectEntries {
            decode: Some(vec![0.0]),
            ..ImageObjectEntries::default()
        },
        ImageObjectEntries {
            decode: Some(too_many),
            ..ImageObjectEntries::default()
        },
        ImageObjectEntries {
            decode: Some(vec![0.0, f64::NAN]),
            ..ImageObjectEntries::default()
        },
        ImageObjectEntries {
            decode: Some(vec![0.0, f64::INFINITY]),
            ..ImageObjectEntries::default()
        },
        ImageObjectEntries {
            decode: Some(vec![f64::NEG_INFINITY, 0.0]),
            ..ImageObjectEntries::default()
        },
    ] {
        assert!(
            edit.set_page_image_object_entries(0, "Im", &entries)
                .is_err()
        );
    }
    for name in ["", &long] {
        let entries = ImageObjectEntries {
            interpolate: Some(true),
            ..ImageObjectEntries::default()
        };
        assert!(
            edit.set_page_image_object_entries(0, name, &entries)
                .is_err(),
            "{name}"
        );
        assert!(edit.clear_page_image_object_entries(0, name).is_err());
    }
    let entries = ImageObjectEntries {
        interpolate: Some(true),
        ..ImageObjectEntries::default()
    };
    assert!(
        edit.set_page_image_object_entries(0, "Missing", &entries)
            .is_err()
    );
    assert!(
        edit.set_page_image_object_entries(0, "Form", &entries)
            .is_err()
    );
    assert!(
        edit.set_page_image_object_entries(1, "Im", &entries)
            .is_err()
    );
    assert!(edit.clear_page_image_object_entries(0, "Form").is_err());
    assert!(edit.clear_page_image_object_entries(1, "Im").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_object_details(0).expect("reads"), before);

    for resources in ["/XObject 42", "/XObject << /Im << /Subtype /Form >> >>"] {
        let doc = open(&one_page(resources));
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_image_object_entries(0, "Im", &entries)
                .is_err(),
            "{resources}"
        );
        assert!(
            edit.clear_page_image_object_entries(0, "Im").is_err(),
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
        edit.set_page_image_object_entries(0, "Im", &entries)
            .is_err()
    );
    assert!(edit.clear_page_image_object_entries(0, "Im").is_err());
}

#[test]
fn bounded_xobject_resource_map() {
    let entries = (0..=4096)
        .map(|i| format!("/I{i} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    let error = doc
        .page_image_object_details(0)
        .expect_err("4097 entries exceed the cap");
    assert!(error.to_string().contains("4096"));
    let mut edit = MutableDocument::new(doc);
    let update = ImageObjectEntries {
        image_mask: Some(true),
        ..ImageObjectEntries::default()
    };
    assert!(
        edit.set_page_image_object_entries(0, "I0", &update)
            .is_err()
    );
    assert!(edit.clear_page_image_object_entries(0, "I0").is_err());

    let entries = (0..4096)
        .map(|i| format!("/I{i} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    assert_eq!(doc.page_image_object_details(0).expect("reads").len(), 4096);
    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_object_entries(0, "I0", &update)
        .expect("existing name at the cap is editable");
    let saved = open(&edit.save_incremental().expect("saves"));
    let details = saved.page_image_object_details(0).expect("reads");
    assert!(details[0].image_mask);
}
