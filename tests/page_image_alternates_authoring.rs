//! Page image `/Alternates` entries (§8.9.5 Table 89): authoring.

extern crate alloc;

use pdf2::{Dictionary, Document, ImageAlternate, MutableDocument, Object, ObjectId};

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

fn image_stream(alternates: &str) -> Vec<u8> {
    stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 \
             /BitsPerComponent 8 /ColorSpace /DeviceGray {alternates}"
        ),
        b"\x00",
    )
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
    match resolve_object(doc, resources.get(b"XObject")?)? {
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

fn alternate(image: u32, default_for_printing: bool, optional_content: &[u32]) -> ImageAlternate {
    ImageAlternate {
        image: Some(ObjectId::new(image, 0)),
        direct: false,
        default_for_printing,
        optional_content: optional_content
            .iter()
            .map(|number| ObjectId::new(*number, 0))
            .collect(),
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
             /ColorSpace /DeviceGray",
            b"\x04",
        ),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b"q Q"),
        image_stream(""),
        text("<< /Type /OCG /Name (A) >>"),
        text("<< /Type /OCMD /OCGs [10 0 R] /P /AnyOn >>"),
        text("<< /Type /OCG /Name (B) >>"),
    ])
}

#[test]
fn set_update_clear_preserves_keys_and_page_isolation() {
    let original = shared_pdf();
    let doc = open(&original);
    assert!(
        doc.page_image_alternates(0)
            .expect("initial")
            .iter()
            .all(|entry| entry.alternates.is_empty())
    );
    let mut edit = MutableDocument::new(doc);
    let first = alternate(9, true, &[10, 11]);
    edit.set_page_image_alternates(0, "Im1", std::slice::from_ref(&first))
        .expect("sets");
    let saved_bytes = edit.save_incremental().expect("saves");
    assert!(saved_bytes.starts_with(&original));
    let saved = open(&saved_bytes);
    let entries0 = saved.page_image_alternates(0).expect("reads page 0");
    assert_eq!(entries0.len(), 2);
    assert_eq!(entries0[0].name.as_deref(), Some("Im1"));
    assert_eq!(entries0[0].alternates, alloc::vec![first.clone()]);
    assert!(entries0[1].alternates.is_empty());
    let entries1 = saved.page_image_alternates(1).expect("reads page 1");
    assert!(entries1.iter().all(|entry| entry.alternates.is_empty()));

    let dict = image_dict(&saved, 0, "Im1").expect("image dictionary");
    let Some(Object::Array(written)) = dict.get(b"Alternates") else {
        panic!("Im1 /Alternates must be an array");
    };
    assert_eq!(written.len(), 1);
    let Some(Object::Dictionary(entry)) = written.first() else {
        panic!("alternate entry must be a dictionary");
    };
    assert_eq!(
        entry.get(b"Image"),
        Some(&Object::Reference(ObjectId::new(9, 0)))
    );
    assert_eq!(
        entry.get(b"DefaultForPrinting"),
        Some(&Object::Boolean(true))
    );
    assert_eq!(
        entry.get(b"OC"),
        Some(&Object::Array(alloc::vec![
            Object::Reference(ObjectId::new(10, 0)),
            Object::Reference(ObjectId::new(11, 0)),
        ]))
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
    assert_eq!(
        image_data(&saved, 1, "Im1").as_deref(),
        Some(&b"\x01\x02\x03"[..])
    );
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"ProcSet").is_some());
    assert!(resources.get(b"Custom").is_some());
    let map = xobject_map(&saved, 0).expect("xobject map");
    assert!(map.get(b"Form").is_some());
    assert!(map.get(b"Im2").is_some());
    assert_eq!(
        image_dict(&saved, 0, "Form").expect("form").get(b"Subtype"),
        Some(&Object::Name(b"Form".to_vec()))
    );

    let mut edit = MutableDocument::new(saved);
    let second = alternate(9, false, &[12]);
    edit.set_page_image_alternates(0, "Im1", std::slice::from_ref(&second))
        .expect("updates");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.page_image_alternates(0).expect("reads")[0].alternates,
        alloc::vec![second]
    );
    assert_eq!(
        image_dict(&saved, 0, "Im1").expect("image").get(b"KeepMe"),
        Some(&Object::Integer(42))
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_alternates(0, "Im1").expect("clears");
    let cleared_bytes = edit.save_incremental().expect("saves");
    let saved = open(&cleared_bytes);
    let dict = image_dict(&saved, 0, "Im1").expect("image resource kept");
    assert!(dict.get(b"Alternates").is_none());
    assert_eq!(dict.get(b"KeepMe"), Some(&Object::Integer(42)));
    assert!(image_dict(&saved, 0, "Form").is_some());
    assert_eq!(
        image_data(&saved, 0, "Im1").as_deref(),
        Some(&b"\x01\x02\x03"[..])
    );
    assert!(
        saved
            .page_image_alternates(0)
            .expect("reads")
            .iter()
            .all(|entry| entry.alternates.is_empty())
    );
    assert!(
        saved
            .page_image_alternates(1)
            .expect("reads")
            .iter()
            .all(|entry| entry.alternates.is_empty())
    );

    let mut edit = MutableDocument::new(open(&cleared_bytes));
    edit.clear_page_image_alternates(0, "Im1")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(image_dict(&saved, 0, "Im1").is_some());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_image_alternates(0, "Im1", &[])
        .expect("empty writes empty array");
    let saved = open(&edit.save_incremental().expect("saves"));
    let dict = image_dict(&saved, 0, "Im1").expect("image");
    assert_eq!(dict.get(b"Alternates"), Some(&Object::Array(Vec::new())));

    let before = saved.page_image_alternates(0).expect("reads");
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_alternates(0, "Missing")
        .expect("absent resource is a no-op");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_alternates(0).expect("reads"), before);
}

#[test]
fn set_and_clear_direct_image_dictionary() {
    let doc = open(&pdf(&[
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        text(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources \
             << /XObject << /Im << /Subtype /Image /Width 1 /Height 1 /Keep 3 >> >> >> >>",
        ),
        image_stream(""),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_alternates(0, "Im", &[alternate(4, false, &[])])
        .expect("sets direct dictionary");
    let saved = open(&edit.save_incremental().expect("saves"));
    let entries = saved.page_image_alternates(0).expect("reads");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name.as_deref(), Some("Im"));
    assert_eq!(entries[0].alternates, alloc::vec![alternate(4, false, &[])]);
    let dict = image_dict(&saved, 0, "Im").expect("image");
    assert_eq!(dict.get(b"Keep"), Some(&Object::Integer(3)));
    assert_eq!(dict.get(b"Subtype"), Some(&Object::Name(b"Image".to_vec())));
    assert!(matches!(dict.get(b"Alternates"), Some(Object::Array(_))));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_image_alternates(0, "Im")
        .expect("clears direct dictionary");
    let saved = open(&edit.save_incremental().expect("saves"));
    let entries = saved.page_image_alternates(0).expect("reads");
    assert_eq!(entries.len(), 1);
    assert!(entries[0].alternates.is_empty());
    let dict = image_dict(&saved, 0, "Im").expect("image kept");
    assert_eq!(dict.get(b"Keep"), Some(&Object::Integer(3)));
    assert_eq!(dict.get(b"Subtype"), Some(&Object::Name(b"Image".to_vec())));
    assert!(dict.get(b"Alternates").is_none());
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&shared_pdf());
    let before = doc.page_image_alternates(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    let valid = alternate(9, false, &[10]);
    let too_many_oc: Vec<ObjectId> = (0..=4096).map(|_| ObjectId::new(10, 0)).collect();
    let too_many_alternates = alloc::vec![valid.clone(); 4097];
    for bad in [
        ImageAlternate {
            image: Some(ObjectId::new(9, 0)),
            direct: true,
            default_for_printing: false,
            optional_content: Vec::new(),
        },
        ImageAlternate {
            image: None,
            direct: false,
            default_for_printing: false,
            optional_content: Vec::new(),
        },
        alternate(8, false, &[]),
        alternate(10, false, &[]),
        alternate(99, false, &[]),
        ImageAlternate {
            image: Some(ObjectId::new(9, 0)),
            direct: false,
            default_for_printing: false,
            optional_content: alloc::vec![ObjectId::new(8, 0)],
        },
        ImageAlternate {
            image: Some(ObjectId::new(9, 0)),
            direct: false,
            default_for_printing: false,
            optional_content: alloc::vec![ObjectId::new(1, 0)],
        },
        ImageAlternate {
            image: Some(ObjectId::new(9, 0)),
            direct: false,
            default_for_printing: false,
            optional_content: alloc::vec![ObjectId::new(99, 0)],
        },
        ImageAlternate {
            image: Some(ObjectId::new(9, 0)),
            direct: false,
            default_for_printing: false,
            optional_content: too_many_oc.clone(),
        },
    ] {
        assert!(
            edit.set_page_image_alternates(0, "Im1", std::slice::from_ref(&bad))
                .is_err(),
            "{bad:?}"
        );
    }
    assert!(
        edit.set_page_image_alternates(0, "Im1", &too_many_alternates)
            .is_err()
    );
    let valid_slice = std::slice::from_ref(&valid);
    assert!(
        edit.set_page_image_alternates(0, "Missing", valid_slice)
            .is_err()
    );
    assert!(
        edit.set_page_image_alternates(0, "Form", valid_slice)
            .is_err()
    );
    assert!(edit.set_page_image_alternates(0, "", valid_slice).is_err());
    let long = "x".repeat(4097);
    assert!(
        edit.set_page_image_alternates(0, &long, valid_slice)
            .is_err()
    );
    assert!(
        edit.set_page_image_alternates(2, "Im1", valid_slice)
            .is_err()
    );
    assert!(edit.clear_page_image_alternates(0, "Form").is_err());
    assert!(edit.clear_page_image_alternates(0, "").is_err());
    assert!(edit.clear_page_image_alternates(2, "Im1").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_image_alternates(0).expect("reads"), before);

    for resources in ["/XObject 42", "/XObject << /Im << /Subtype /Form >> >>"] {
        let doc = open(&one_page(resources));
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_image_alternates(0, "Im", &[]).is_err(),
            "{resources}"
        );
        assert!(
            edit.clear_page_image_alternates(0, "Im").is_err(),
            "{resources}"
        );
    }

    let direct = Document::open(pdf(&[
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text(
            "<< /Type /Pages /Kids [<< /Type /Page /MediaBox [0 0 100 100] \
             /Resources << /XObject << /Im << /Subtype /Image >> >> >>] /Count 1 >>",
        ),
    ]))
    .expect("direct page opens");
    let mut edit = MutableDocument::new(direct);
    assert!(edit.set_page_image_alternates(0, "Im", &[]).is_err());
    assert!(edit.clear_page_image_alternates(0, "Im").is_err());
}

#[test]
fn bounded_xobject_resource_map() {
    let entries = (0..=4096)
        .map(|index| format!("/I{index} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    let error = doc
        .page_image_alternates(0)
        .expect_err("4097 entries exceed the cap");
    assert!(error.to_string().contains("4096"));
    let mut edit = MutableDocument::new(doc);
    assert!(edit.set_page_image_alternates(0, "I0", &[]).is_err());
    assert!(edit.clear_page_image_alternates(0, "I0").is_err());

    let entries = (0..4096)
        .map(|index| format!("/I{index} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    assert_eq!(doc.page_image_alternates(0).expect("reads").len(), 4096);
    let mut edit = MutableDocument::new(doc);
    edit.set_page_image_alternates(0, "I0", &[])
        .expect("existing name at the cap is editable");
    let saved = open(&edit.save_incremental().expect("saves"));
    let read = saved.page_image_alternates(0).expect("reads");
    assert_eq!(read.len(), 4096);
    assert!(read[0].alternates.is_empty());
}
