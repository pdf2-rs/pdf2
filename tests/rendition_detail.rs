//! Common rendition dictionary detail reading and authoring (§13.2.3.1
//! Tables 277 and 278).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, RenditionDetail, RenditionKind,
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

fn open(objects: &[String]) -> Document {
    Document::open(pdf(objects)).expect("opens")
}

fn opened(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("reopens")
}

fn dictionary(entries: Vec<(&str, Object)>) -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(key, value);
    }
    dict
}

fn criteria(value: i64) -> Dictionary {
    dictionary(vec![("V", Object::Integer(value))])
}

fn base_objects() -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Rendition /S /MR /N (Main clip) /MH << /C << /V 1 >> >> \
         /BE << /C << /V 2 >> >> /C << /Type /MediaClip /S /MCD >> \
         /P << /Volume 100 >> /Custom (keep) >>"
            .into(),
        "<< /S /SR /R 4 0 R /Custom 7 >>".into(),
        "<< /S /MR /Type null /N null /MH null /BE null >>".into(),
        "<< /Type /MediaCriteria /V [1 2] >>".into(),
        "<< /S /MR /MH 9 0 R /BE 10 0 R >>".into(),
        "<< /C 7 0 R >>".into(),
        "<< /C << /Type /MediaCriteria >> >>".into(),
        "<< /Type /Rendition /S /MR /N (Stream) /Length 3 >>\nstream\nabc\nendstream".into(),
        "42".into(),
    ]
}

fn object_dict(document: &Document, id: ObjectId) -> Dictionary {
    document
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dictionary")
}

fn media_detail(name: &str) -> RenditionDetail {
    RenditionDetail {
        object_type: Some("Rendition".into()),
        kind: RenditionKind::Media,
        name: Some(name.into()),
        mh: None,
        be: None,
    }
}

#[test]
fn reads_common_details_and_missing_optional_entries() {
    let document = open(&base_objects());
    assert_eq!(
        document
            .rendition_detail(ObjectId::new(4, 0))
            .expect("reads full"),
        RenditionDetail {
            object_type: Some("Rendition".into()),
            kind: RenditionKind::Media,
            name: Some("Main clip".into()),
            mh: Some(dictionary(vec![("C", Object::Dictionary(criteria(1)))])),
            be: Some(dictionary(vec![("C", Object::Dictionary(criteria(2)))])),
        }
    );
    assert_eq!(
        document
            .rendition_detail(ObjectId::new(5, 0))
            .expect("reads selector"),
        RenditionDetail {
            object_type: None,
            kind: RenditionKind::Selector,
            name: None,
            mh: None,
            be: None,
        }
    );
    assert_eq!(
        document
            .rendition_detail(ObjectId::new(6, 0))
            .expect("reads nulls"),
        RenditionDetail {
            object_type: None,
            kind: RenditionKind::Media,
            name: None,
            mh: None,
            be: None,
        }
    );
    assert_eq!(
        document
            .rendition_detail(ObjectId::new(8, 0))
            .expect("reads indirect MH/BE"),
        RenditionDetail {
            object_type: None,
            kind: RenditionKind::Media,
            name: None,
            mh: Some(dictionary(vec![(
                "C",
                Object::Reference(ObjectId::new(7, 0))
            )])),
            be: Some(dictionary(vec![(
                "C",
                Object::Dictionary(dictionary(vec![("Type", Object::name("MediaCriteria"))])),
            )])),
        }
    );
    assert_eq!(
        document
            .rendition_detail(ObjectId::new(11, 0))
            .expect("reads stream rendition"),
        RenditionDetail {
            object_type: Some("Rendition".into()),
            kind: RenditionKind::Media,
            name: Some("Stream".into()),
            mh: None,
            be: None,
        }
    );
}

#[test]
fn set_and_clear_preserve_s_and_unrelated_keys() {
    let bytes = pdf(&base_objects());
    let mut edit = MutableDocument::new(opened(&bytes));
    let mh = dictionary(vec![
        ("C", Object::Dictionary(criteria(3))),
        ("Extra", Object::Integer(9)),
    ]);
    edit.set_rendition_detail(
        ObjectId::new(4, 0),
        &RenditionDetail {
            object_type: Some("Rendition".into()),
            kind: RenditionKind::Media,
            name: Some("Renamed".into()),
            mh: Some(mh.clone()),
            be: None,
        },
    )
    .expect("set");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&bytes));
    let reopened = opened(&saved);
    assert_eq!(
        reopened
            .rendition_detail(ObjectId::new(4, 0))
            .expect("reads"),
        RenditionDetail {
            object_type: Some("Rendition".into()),
            kind: RenditionKind::Media,
            name: Some("Renamed".into()),
            mh: Some(mh),
            be: None,
        }
    );
    let dict = object_dict(&reopened, ObjectId::new(4, 0));
    assert_eq!(dict.get(b"S"), Some(&Object::name("MR")));
    assert_eq!(
        dict.get(b"C"),
        Some(&Object::Dictionary(dictionary(vec![
            ("Type", Object::name("MediaClip")),
            ("S", Object::name("MCD")),
        ])))
    );
    assert_eq!(
        dict.get(b"P"),
        Some(&Object::Dictionary(dictionary(vec![(
            "Volume",
            Object::Integer(100)
        )])))
    );
    assert_eq!(dict.get(b"Custom"), Some(&Object::string("keep")));

    let mut edit = MutableDocument::new(opened(&saved));
    edit.clear_rendition_detail(ObjectId::new(4, 0))
        .expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = opened(&saved);
    let dict = object_dict(&reopened, ObjectId::new(4, 0));
    assert_eq!(dict.get(b"S"), Some(&Object::name("MR")));
    assert_eq!(dict.get(b"Type"), None);
    assert_eq!(dict.get(b"N"), None);
    assert_eq!(dict.get(b"MH"), None);
    assert_eq!(dict.get(b"BE"), None);
    assert_eq!(dict.get(b"Custom"), Some(&Object::string("keep")));
    assert_eq!(
        reopened
            .rendition_detail(ObjectId::new(4, 0))
            .expect("reads cleared"),
        RenditionDetail {
            object_type: None,
            kind: RenditionKind::Media,
            name: None,
            mh: None,
            be: None,
        }
    );

    let mut edit = MutableDocument::new(opened(&saved));
    edit.clear_rendition_detail(ObjectId::new(5, 0))
        .expect("clear selector");
    let reopened = opened(&edit.save_incremental().expect("save selector"));
    let dict = object_dict(&reopened, ObjectId::new(5, 0));
    assert_eq!(dict.get(b"S"), Some(&Object::name("SR")));
    assert_eq!(
        dict.get(b"R"),
        Some(&Object::Reference(ObjectId::new(4, 0)))
    );
    assert_eq!(dict.get(b"Custom"), Some(&Object::Integer(7)));
}

#[test]
fn set_preserves_stream_rendition_bytes() {
    let bytes = pdf(&base_objects());
    let mut edit = MutableDocument::new(opened(&bytes));
    edit.set_rendition_detail(ObjectId::new(11, 0), &media_detail("Streamed"))
        .expect("set stream");
    let reopened = opened(&edit.save_incremental().expect("save stream"));
    assert_eq!(
        reopened
            .rendition_detail(ObjectId::new(11, 0))
            .expect("read stream"),
        media_detail("Streamed")
    );
    let Object::Stream(stream) = reopened
        .get_object(ObjectId::new(11, 0))
        .expect("stream object")
    else {
        panic!("rendition stream is not a stream");
    };
    assert_eq!(stream.data(), b"abc");
    assert_eq!(stream.dict().get(b"S"), Some(&Object::name("MR")));
}

#[test]
fn rejects_invalid_details_and_targets_before_changing() {
    let bytes = pdf(&base_objects());
    let mut edit = MutableDocument::new(opened(&bytes));
    let selector = RenditionDetail {
        kind: RenditionKind::Selector,
        ..media_detail("ok")
    };
    assert!(
        edit.set_rendition_detail(ObjectId::new(4, 0), &selector)
            .is_err()
    );
    assert!(
        edit.set_rendition_detail(
            ObjectId::new(7, 0),
            &RenditionDetail {
                object_type: None,
                kind: RenditionKind::Media,
                name: Some("no /S".into()),
                mh: None,
                be: None,
            },
        )
        .is_err()
    );
    assert!(
        edit.set_rendition_detail(ObjectId::new(12, 0), &media_detail("not a dict"))
            .is_err()
    );
    assert!(
        edit.set_rendition_detail(
            ObjectId::new(4, 0),
            &RenditionDetail {
                object_type: Some("Other".into()),
                ..media_detail("ok")
            },
        )
        .is_err()
    );
    let long = "x".repeat(4097);
    assert!(
        edit.set_rendition_detail(
            ObjectId::new(4, 0),
            &RenditionDetail {
                name: Some(long),
                ..media_detail("ok")
            },
        )
        .is_err()
    );
    assert!(
        edit.set_rendition_detail(
            ObjectId::new(4, 0),
            &RenditionDetail {
                mh: Some(dictionary(vec![("C", Object::Integer(1))])),
                ..media_detail("ok")
            },
        )
        .is_err()
    );
    let mut many = Dictionary::new();
    for index in 0..4097 {
        many.insert(format!("K{index}").into_bytes(), Object::Integer(0));
    }
    assert!(
        edit.set_rendition_detail(
            ObjectId::new(4, 0),
            &RenditionDetail {
                mh: Some(many.clone()),
                ..media_detail("ok")
            },
        )
        .is_err()
    );
    assert!(
        edit.set_rendition_detail(
            ObjectId::new(4, 0),
            &RenditionDetail {
                be: Some(dictionary(vec![("C", Object::Dictionary(many))])),
                ..media_detail("ok")
            },
        )
        .is_err()
    );
    assert!(edit.clear_rendition_detail(ObjectId::new(7, 0)).is_err());
    assert!(edit.clear_rendition_detail(ObjectId::new(12, 0)).is_err());
    assert!(edit.clear_rendition_detail(ObjectId::new(99, 0)).is_err());
    assert!(edit.changes().is_empty());
}

fn rendition_document(rendition: &str) -> Document {
    open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        rendition.into(),
    ])
}

#[test]
fn rejects_malformed_rendition_dictionaries() {
    for bad in [
        "42",
        "<< /Type /Rendition /N (x) >>",
        "<< /S /XX >>",
        "<< /S 1 >>",
        "<< /Type /Other /S /MR >>",
        "<< /Type 1 /S /MR >>",
        "<< /S /MR /N 1 >>",
        "<< /S /MR /MH 1 >>",
        "<< /S /MR /BE 1 >>",
        "<< /S /MR /MH << /C 1 >> >>",
        "<< /S /MR /BE << /C 1 >> >>",
    ] {
        let result = rendition_document(bad).rendition_detail(ObjectId::new(4, 0));
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {bad}, got {result:?}"
        );
    }
}

#[test]
fn caps_rendition_and_mh_be_entries() {
    let long = format!("({})", "x".repeat(4097));
    let mut keys = String::new();
    for index in 0..4097 {
        keys.push_str(&format!("/K{index} 0 "));
    }
    let long_rendition = format!("<< /S /MR /N {long} >>");
    assert!(matches!(
        rendition_document(&long_rendition).rendition_detail(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
    let rendition = format!("<< /S /MR {keys} >>");
    assert!(matches!(
        rendition_document(&rendition).rendition_detail(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
    let mh = format!("<< /S /MR /MH << {keys} >> >>");
    assert!(matches!(
        rendition_document(&mh).rendition_detail(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
    let criteria = format!("<< /S /MR /BE << /C << {keys} >> >> >>");
    assert!(matches!(
        rendition_document(&criteria).rendition_detail(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
    let long_name = format!("<< /S /{} >>", "x".repeat(4097));
    assert!(matches!(
        rendition_document(&long_name).rendition_detail(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
}
