//! Page XObject `/OC` optional-content authoring (§8.11, Table 97): round
//! trips, key and stream preservation, refusals and bounds.

use pdf2::{
    Dictionary, Document, MAX_XOBJECT_OC_DEPTH, MAX_XOBJECT_OC_ENTRIES, MutableDocument, Object,
    ObjectId, PdfString, XObjectOptionalContent,
};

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

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn ocg(name: &str) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("OCG"));
    let mut text = PdfString::literal(Vec::new());
    text.set_text_value(name);
    dict.insert("Name", Object::String(text));
    dict
}

fn ocmd(group: ObjectId) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("OCMD"));
    dict.insert("OCGs", Object::Array(vec![Object::Reference(group)]));
    dict.insert("P", Object::name("AnyOn"));
    dict
}

fn authoring_fixture() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources 5 0 R >>".into(),
        "<< /XObject << /Im 6 0 R /Direct << /Subtype /Form /BBox [0 0 1 1] \
         /OC << /Type /OCG /Name (Old) >> >> /Proc << /Subtype /PS >> >> \
         /Custom << /Flag true >> >>"
            .into(),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /KeepMe 42",
            "stream-bytes",
        ),
        "<< /Type /OCG /Name (Layer A) >>".into(),
        "<< /Type /OCMD /OCGs [7 0 R] /P /AnyOn >>".into(),
    ])
}

fn xobject_dict(doc: &Document, page: usize, name: &str) -> Dictionary {
    let resources = doc.page(page).expect("page").resources.expect("resources");
    let map = match resources.get(b"XObject").expect("map") {
        Object::Dictionary(map) => map.clone(),
        Object::Reference(id) => match doc.get_object(*id).expect("map") {
            Object::Dictionary(map) => map,
            _ => panic!("map is not a dictionary"),
        },
        _ => panic!("map is malformed"),
    };
    match map.get(name.as_bytes()).expect("entry") {
        Object::Dictionary(dict) => dict.clone(),
        Object::Reference(id) => match doc.get_object(*id).expect("object") {
            Object::Stream(stream) => stream.dict().clone(),
            Object::Dictionary(dict) => dict,
            _ => panic!("target is not a stream or dictionary"),
        },
        _ => panic!("entry is malformed"),
    }
}

#[test]
fn authors_references_direct_dictionaries_and_arrays_round_trip() {
    let base = authoring_fixture();
    let group = ObjectId::new(7, 0);
    let membership = ObjectId::new(8, 0);

    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_xobject_optional_content(
        0,
        "Im",
        Some(&XObjectOptionalContent::GroupReference(group)),
    )
    .expect("sets group reference");
    let saved = edit.save_incremental().expect("saves");
    let doc = open(&saved);
    let entries = doc.page_xobject_optional_content(0).expect("reads");
    assert_eq!(
        entries
            .iter()
            .find(|entry| entry.name == "Im")
            .expect("Im entry")
            .optional_content,
        Some(XObjectOptionalContent::GroupReference(group))
    );
    let img = xobject_dict(&doc, 0, "Im");
    assert_eq!(img.get(b"KeepMe"), Some(&Object::Integer(42)));
    assert_eq!(img.get(b"Width"), Some(&Object::Integer(1)));
    match doc.get_object(ObjectId::new(6, 0)).expect("stream") {
        Object::Stream(stream) => assert_eq!(stream.data(), b"stream-bytes"),
        _ => panic!("not a stream"),
    }
    let resources = doc.page(0).expect("page").resources.expect("resources");
    assert_eq!(
        resources
            .get(b"Custom")
            .and_then(Object::as_dict)
            .and_then(|dict| dict.get(b"Flag")),
        Some(&Object::Boolean(true))
    );
    let direct = xobject_dict(&doc, 0, "Direct");
    assert!(matches!(direct.get(b"OC"), Some(Object::Dictionary(dict))
            if dict.get(b"Name").is_some()));

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_xobject_optional_content(
        0,
        "Im",
        Some(&XObjectOptionalContent::MembershipReference(membership)),
    )
    .expect("sets membership reference");
    let saved = edit.save_incremental().expect("saves");
    let doc = open(&saved);
    let entries = doc.page_xobject_optional_content(0).expect("reads");
    assert_eq!(
        entries
            .iter()
            .find(|entry| entry.name == "Im")
            .expect("Im entry")
            .optional_content,
        Some(XObjectOptionalContent::MembershipReference(membership))
    );

    let direct_group = ocg("Direct New");
    let direct_member = ocmd(group);
    let array = XObjectOptionalContent::Array(vec![
        XObjectOptionalContent::GroupReference(group),
        XObjectOptionalContent::Group(direct_group.clone()),
        XObjectOptionalContent::Membership(direct_member.clone()),
    ]);
    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_xobject_optional_content(0, "Im", Some(&array))
        .expect("sets array");
    let saved = edit.save_incremental().expect("saves");
    let doc = open(&saved);
    let entries = doc.page_xobject_optional_content(0).expect("reads");
    assert_eq!(
        entries
            .iter()
            .find(|entry| entry.name == "Im")
            .expect("Im entry")
            .optional_content,
        Some(array)
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_xobject_optional_content(
        0,
        "Direct",
        Some(&XObjectOptionalContent::Group(direct_group.clone())),
    )
    .expect("sets direct group");
    let saved = edit.save_incremental().expect("saves");
    let doc = open(&saved);
    let direct = xobject_dict(&doc, 0, "Direct");
    assert_eq!(
        direct.get(b"OC").and_then(Object::as_dict),
        Some(&direct_group)
    );
    assert!(direct.get(b"BBox").is_some(), "other keys are preserved");
    let page_one = doc.page_xobject_optional_content(1).expect("reads page 1");
    let old = page_one
        .iter()
        .find(|entry| entry.name == "Direct")
        .expect("page 1 Direct")
        .optional_content
        .as_ref()
        .expect("old group");
    assert!(
        matches!(old, XObjectOptionalContent::Group(dict)
            if matches!(dict.get(b"Name"), Some(Object::String(name)) if name.text_value() == "Old")),
        "a direct entry rewrites page-local resources"
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_xobject_optional_content(0, "Im")
        .expect("clears");
    edit.clear_page_xobject_optional_content(0, "Direct")
        .expect("clears direct");
    edit.clear_page_xobject_optional_content(0, "Missing")
        .expect("unknown resource is a no-op");
    let saved = edit.save_incremental().expect("saves");
    let doc = open(&saved);
    let entries = doc.page_xobject_optional_content(0).expect("reads");
    for name in ["Im", "Direct"] {
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.name == name)
                .expect("entry")
                .optional_content,
            None
        );
    }
    let img = xobject_dict(&doc, 0, "Im");
    assert_eq!(img.get(b"KeepMe"), Some(&Object::Integer(42)));
    match doc.get_object(ObjectId::new(6, 0)).expect("stream") {
        Object::Stream(stream) => assert_eq!(stream.data(), b"stream-bytes"),
        _ => panic!("not a stream"),
    }
    assert!(xobject_dict(&doc, 0, "Direct").get(b"BBox").is_some());
}

#[test]
fn authoring_refuses_invalid_values_and_leaves_document_unchanged() {
    let base = authoring_fixture();
    let mut edit = MutableDocument::new(open(&base));
    let before = edit.save_incremental().expect("baseline");
    let group = ObjectId::new(7, 0);
    let membership = ObjectId::new(8, 0);

    assert!(
        edit.set_page_xobject_optional_content(
            0,
            "Im",
            Some(&XObjectOptionalContent::GroupReference(membership))
        )
        .is_err(),
        "an OCMD is not a group reference"
    );
    assert!(
        edit.set_page_xobject_optional_content(
            0,
            "Im",
            Some(&XObjectOptionalContent::MembershipReference(group))
        )
        .is_err(),
        "an OCG is not a membership reference"
    );
    assert!(
        edit.set_page_xobject_optional_content(
            0,
            "Im",
            Some(&XObjectOptionalContent::GroupReference(ObjectId::new(
                99, 0
            )))
        )
        .is_err(),
        "a missing target is refused"
    );
    assert!(
        edit.set_page_xobject_optional_content(
            0,
            "Im",
            Some(&XObjectOptionalContent::Group(ocmd(group)))
        )
        .is_err(),
        "a direct OCMD is not a group"
    );
    assert!(
        edit.set_page_xobject_optional_content(
            0,
            "Im",
            Some(&XObjectOptionalContent::Membership(ocg("Wrong")))
        )
        .is_err(),
        "a direct OCG is not a membership"
    );
    assert!(
        edit.set_page_xobject_optional_content(0, "Missing", None)
            .is_err(),
        "a set on an unknown resource is refused"
    );
    assert!(
        edit.set_page_xobject_optional_content(0, "", None).is_err(),
        "an empty resource name is refused"
    );
    assert!(
        edit.set_page_xobject_optional_content(0, "Proc", None)
            .is_err(),
        "a non-Image, non-Form XObject is refused"
    );
    assert!(
        edit.clear_page_xobject_optional_content(0, "Proc").is_err(),
        "a non-Image, non-Form XObject is refused on clear"
    );
    assert!(
        edit.set_page_xobject_optional_content(
            9,
            "Im",
            Some(&XObjectOptionalContent::GroupReference(group))
        )
        .is_err(),
        "an out-of-range page is refused"
    );

    let mut deep = XObjectOptionalContent::GroupReference(group);
    for _ in 0..=MAX_XOBJECT_OC_DEPTH {
        deep = XObjectOptionalContent::Array(vec![deep]);
    }
    assert!(
        edit.set_page_xobject_optional_content(0, "Im", Some(&deep))
            .is_err(),
        "an over-deep array is refused"
    );
    let too_many = XObjectOptionalContent::Array(
        (0..MAX_XOBJECT_OC_ENTRIES)
            .map(|_| XObjectOptionalContent::GroupReference(group))
            .collect(),
    );
    assert!(
        edit.set_page_xobject_optional_content(0, "Im", Some(&too_many))
            .is_err(),
        "too many nodes are refused"
    );

    let after = edit.save_incremental().expect("unchanged");
    assert_eq!(before, after, "refusals leave the document unchanged");
}
