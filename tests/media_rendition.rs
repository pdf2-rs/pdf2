//! Media rendition dictionary detail reading (§13.2.3.2, Table 279).

use pdf2::{
    Dictionary, Document, Error, MediaRendition, Object, ObjectId, RenditionDetail, RenditionKind,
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
         /BE << /C << /V 2 >> >> /C 5 0 R /P 6 0 R /SP 7 0 R /Custom (keep) >>"
            .into(),
        "<< /Type /MediaClip /S /MCD >>".into(),
        "<< /Volume 100 >>".into(),
        "<< /Window 1 >>".into(),
        "<< /S /MR /C 5 0 R /P null /SP null >>".into(),
        "<< /Type /MediaClip /S /MCS >>".into(),
        "<< /S /MR /C 9 0 R >>".into(),
        "<< /Type /Rendition /S /MR /C 5 0 R /Length 3 >>\nstream\nabc\nendstream".into(),
        "<< /S /MR /C 5 0 R /MH 13 0 R /BE 14 0 R >>".into(),
        "<< /C << /V 3 >> >>".into(),
        "<< /C << /V 4 >> >>".into(),
        "<< /S /MR /C 16 0 R >>".into(),
        "5 0 R".into(),
    ]
}

fn with_objects(rendition: &str, extra: &[String]) -> Document {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        rendition.into(),
    ];
    objects.extend(extra.iter().cloned());
    open(&objects)
}

fn rendition_document(rendition: &str) -> Document {
    with_objects(
        rendition,
        &[
            "<< /Type /MediaClip /S /MCD >>".into(),
            "<< /Type /Catalog >>".into(),
            "<< /Type /MediaClip >>".into(),
            "<< /Type /MediaClip /S /MCDX >>".into(),
            "42".into(),
            "<< /Volume 100 >>".into(),
            "42".into(),
        ],
    )
}

fn full_rendition() -> MediaRendition {
    MediaRendition {
        object_type: Some("Rendition".into()),
        kind: RenditionKind::Media,
        name: Some("Main clip".into()),
        mh: Some(dictionary(vec![("C", Object::Dictionary(criteria(1)))])),
        be: Some(dictionary(vec![("C", Object::Dictionary(criteria(2)))])),
        clip: ObjectId::new(5, 0),
        play: Some(ObjectId::new(6, 0)),
        screen: Some(ObjectId::new(7, 0)),
    }
}

#[test]
fn reads_media_rendition_details() {
    let document = open(&base_objects());
    assert_eq!(
        document
            .media_rendition(ObjectId::new(4, 0))
            .expect("reads full"),
        full_rendition()
    );
    assert_eq!(
        document
            .media_rendition(ObjectId::new(8, 0))
            .expect("reads null optional entries"),
        MediaRendition {
            object_type: None,
            kind: RenditionKind::Media,
            name: None,
            mh: None,
            be: None,
            clip: ObjectId::new(5, 0),
            play: None,
            screen: None,
        }
    );
    assert_eq!(
        document
            .media_rendition(ObjectId::new(10, 0))
            .expect("reads media clip section")
            .clip,
        ObjectId::new(9, 0)
    );
    assert_eq!(
        document
            .media_rendition(ObjectId::new(11, 0))
            .expect("reads stream rendition"),
        MediaRendition {
            object_type: Some("Rendition".into()),
            kind: RenditionKind::Media,
            name: None,
            mh: None,
            be: None,
            clip: ObjectId::new(5, 0),
            play: None,
            screen: None,
        }
    );
    let indirect = document
        .media_rendition(ObjectId::new(12, 0))
        .expect("reads indirect MH/BE");
    assert_eq!(
        indirect.mh,
        Some(dictionary(vec![("C", Object::Dictionary(criteria(3)))])),
        "indirect /MH resolves to its dictionary"
    );
    assert_eq!(
        indirect.be,
        Some(dictionary(vec![("C", Object::Dictionary(criteria(4)))])),
        "indirect /BE resolves to its dictionary"
    );
    assert_eq!(
        document
            .media_rendition(ObjectId::new(15, 0))
            .expect("reads chained /C")
            .clip,
        ObjectId::new(5, 0),
        "a chained /C resolves to the media clip"
    );
}

#[test]
fn media_rendition_matches_common_rendition_detail() {
    let document = open(&base_objects());
    let rendition = document
        .media_rendition(ObjectId::new(4, 0))
        .expect("reads media rendition");
    let detail: RenditionDetail = document
        .rendition_detail(ObjectId::new(4, 0))
        .expect("reads common detail");
    assert_eq!(rendition.object_type, detail.object_type);
    assert_eq!(rendition.kind, detail.kind);
    assert_eq!(rendition.name, detail.name);
    assert_eq!(rendition.mh, detail.mh);
    assert_eq!(rendition.be, detail.be);
}

#[test]
fn rejects_malformed_media_renditions() {
    for bad in [
        "42",
        "<< /Type /Rendition /N (x) >>",
        "<< /S /SR /R [] >>",
        "<< /S /XX /C 5 0 R >>",
        "<< /S 1 /C 5 0 R >>",
        "<< /Type /Other /S /MR /C 5 0 R >>",
        "<< /Type 1 /S /MR /C 5 0 R >>",
        "<< /S /MR /N 1 /C 5 0 R >>",
        "<< /S /MR /MH 1 /C 5 0 R >>",
        "<< /S /MR /BE 1 /C 5 0 R >>",
        "<< /S /MR >>",
        "<< /S /MR /C null >>",
        "<< /S /MR /C 42 >>",
        "<< /S /MR /C << /Type /MediaClip /S /MCD >> >>",
        "<< /S /MR /C 6 0 R >>",
        "<< /S /MR /C 7 0 R >>",
        "<< /S /MR /C 8 0 R >>",
        "<< /S /MR /C 9 0 R >>",
        "<< /S /MR /C 5 0 R /P 42 >>",
        "<< /S /MR /C 5 0 R /P 11 0 R >>",
        "<< /S /MR /C 5 0 R /SP 42 >>",
        "<< /S /MR /C 5 0 R /SP 11 0 R >>",
    ] {
        let result = rendition_document(bad).media_rendition(ObjectId::new(4, 0));
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {bad}, got {result:?}"
        );
    }
}

#[test]
fn rejects_cyclic_and_deep_media_rendition_references() {
    let cycle = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /S /MR /C 5 0 R >>".into(),
        "6 0 R".into(),
        "5 0 R".into(),
    ]);
    assert!(matches!(
        cycle.media_rendition(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));

    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /S /MR /C 5 0 R >>".into(),
    ];
    for number in 5..=20 {
        objects.push(format!("{} 0 R", number + 1));
    }
    objects.push("<< /Type /MediaClip /S /MCD >>".into());
    let deep = open(&objects);
    assert!(matches!(
        deep.media_rendition(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn caps_media_rendition_entries() {
    let mut keys = String::new();
    for index in 0..4097 {
        keys.push_str(&format!("/K{index} 0 "));
    }
    let rendition = format!("<< /S /MR /C 5 0 R {keys} >>");
    assert!(matches!(
        rendition_document(&rendition).media_rendition(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));

    let clip = format!("<< /Type /MediaClip /S /MCD {keys} >>");
    let document = with_objects("<< /S /MR /C 5 0 R >>", &[clip]);
    assert!(matches!(
        document.media_rendition(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));

    let play = format!("<< /Volume 100 {keys} >>");
    let document = with_objects(
        "<< /S /MR /C 5 0 R /P 6 0 R >>",
        &["<< /Type /MediaClip /S /MCD >>".into(), play],
    );
    assert!(matches!(
        document.media_rendition(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));

    let screen = format!("<< /Window 1 {keys} >>");
    let document = with_objects(
        "<< /S /MR /C 5 0 R /SP 6 0 R >>",
        &["<< /Type /MediaClip /S /MCD >>".into(), screen],
    );
    assert!(matches!(
        document.media_rendition(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
}
