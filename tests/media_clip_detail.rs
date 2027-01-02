//! Media clip dictionary detail reading (§13.2.4, Tables 284–289).

use pdf2::{
    AlternateText, Dictionary, Document, Error, MediaClipDetail, MediaClipKind, MediaPermissions,
    Object, ObjectId, Stream,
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

fn filespec() -> Object {
    Object::Dictionary(dictionary(vec![
        ("Type", Object::name("Filespec")),
        ("F", Object::string("main.mp4")),
    ]))
}

fn form_xobject() -> Object {
    Object::Stream(Stream::new(
        dictionary(vec![
            ("Type", Object::name("XObject")),
            ("Subtype", Object::name("Form")),
            (
                "BBox",
                Object::array([
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(1),
                    Object::Integer(1),
                ]),
            ),
            ("Length", Object::Integer(3)),
        ]),
        b"abc".to_vec(),
    ))
}

fn base_objects() -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /MediaClip /S /MCD /N (Main clip) /D 5 0 R /CT (video/mp4) \
         /P << /Type /MediaPermissions /TF (TEMPACCESS) >> \
         /Alt [(en-US) (Main) (fr) (Principal) () <44E966617574>] \
         /PL << /Type /MediaPlayers /MU [] >> \
         /MH << /BU (https://example.com/) >> \
         /BE << /BU (https://fallback.example.com/) >> \
         /Custom (keep) >>"
            .into(),
        "<< /Type /Filespec /F (main.mp4) >>".into(),
        "<< /Type /MediaClip /S /MCS /N (Section) /D 12 0 R \
         /Alt [(en) (Section)] \
         /MH << /B << /Type /MediaOffset /S /T /T << /T [0 1000] >> >> >> \
         /BE << /E 7 0 R >> >>"
            .into(),
        "<< /Type /MediaOffset /S /F /F 42 >>".into(),
        "<< /Type null /S /MCD /N null /D null /CT null /P null /Alt null /PL null /MH null /BE null >>".into(),
        "<< /S /MCD /D 10 0 R >>".into(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 3 >>\nstream\nabc\nendstream".into(),
        "<< /S /MCS /D 12 0 R >>".into(),
        "<< /S /MCD /N (Nested) >>".into(),
        "42".into(),
    ]
}

fn full_detail() -> MediaClipDetail {
    MediaClipDetail {
        object_type: Some("MediaClip".into()),
        kind: MediaClipKind::Data,
        name: Some("Main clip".into()),
        data: Some(filespec()),
        content_type: Some("video/mp4".into()),
        permissions: Some(MediaPermissions {
            object_type: Some("MediaPermissions".into()),
            temporary_file: Some("TEMPACCESS".into()),
        }),
        alternate_text: Some(vec![
            AlternateText {
                language: Some("en-US".into()),
                text: "Main".into(),
            },
            AlternateText {
                language: Some("fr".into()),
                text: "Principal".into(),
            },
            AlternateText {
                language: None,
                text: "Défaut".into(),
            },
        ]),
        players: Some(dictionary(vec![
            ("Type", Object::name("MediaPlayers")),
            ("MU", Object::Array(Vec::new())),
        ])),
        mh: Some(dictionary(vec![(
            "BU",
            Object::string("https://example.com/"),
        )])),
        be: Some(dictionary(vec![(
            "BU",
            Object::string("https://fallback.example.com/"),
        )])),
    }
}

#[test]
fn reads_details_and_missing_optional_entries() {
    let document = open(&base_objects());
    assert_eq!(
        document
            .media_clip_detail(ObjectId::new(4, 0))
            .expect("reads full"),
        full_detail()
    );
    assert_eq!(
        document
            .media_clip_detail(ObjectId::new(6, 0))
            .expect("reads section"),
        MediaClipDetail {
            object_type: Some("MediaClip".into()),
            kind: MediaClipKind::Section,
            name: Some("Section".into()),
            data: Some(Object::Dictionary(dictionary(vec![
                ("S", Object::name("MCD")),
                ("N", Object::string("Nested")),
            ]))),
            content_type: None,
            permissions: None,
            alternate_text: Some(vec![AlternateText {
                language: Some("en".into()),
                text: "Section".into(),
            }]),
            players: None,
            mh: Some(dictionary(vec![(
                "B",
                Object::Dictionary(dictionary(vec![
                    ("Type", Object::name("MediaOffset")),
                    ("S", Object::name("T")),
                    (
                        "T",
                        Object::Dictionary(dictionary(vec![(
                            "T",
                            Object::array([Object::Integer(0), Object::Integer(1000)]),
                        )])),
                    ),
                ])),
            )])),
            be: Some(dictionary(vec![(
                "E",
                Object::Reference(ObjectId::new(7, 0)),
            )])),
        }
    );
    assert_eq!(
        document
            .media_clip_detail(ObjectId::new(8, 0))
            .expect("reads nulls"),
        MediaClipDetail {
            object_type: None,
            kind: MediaClipKind::Data,
            name: None,
            data: None,
            content_type: None,
            permissions: None,
            alternate_text: None,
            players: None,
            mh: None,
            be: None,
        }
    );
    assert_eq!(
        document
            .media_clip_detail(ObjectId::new(9, 0))
            .expect("reads indirect stream data"),
        MediaClipDetail {
            object_type: None,
            kind: MediaClipKind::Data,
            name: None,
            data: Some(form_xobject()),
            content_type: None,
            permissions: None,
            alternate_text: None,
            players: None,
            mh: None,
            be: None,
        }
    );
    assert_eq!(
        document
            .media_clip_detail(ObjectId::new(11, 0))
            .expect("reads indirect section data"),
        MediaClipDetail {
            object_type: None,
            kind: MediaClipKind::Section,
            name: None,
            data: Some(Object::Dictionary(dictionary(vec![
                ("S", Object::name("MCD")),
                ("N", Object::string("Nested")),
            ]))),
            content_type: None,
            permissions: None,
            alternate_text: None,
            players: None,
            mh: None,
            be: None,
        }
    );
}

#[test]
fn resolves_indirect_common_entries() {
    let document = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /S 5 0 R /Type 6 0 R /N 7 0 R /Alt 8 0 R >>".into(),
        "/MCD".into(),
        "/MediaClip".into(),
        "(Indirect name)".into(),
        "[(en) (Indirect)]".into(),
    ]);
    assert_eq!(
        document
            .media_clip_detail(ObjectId::new(4, 0))
            .expect("reads indirect"),
        MediaClipDetail {
            object_type: Some("MediaClip".into()),
            kind: MediaClipKind::Data,
            name: Some("Indirect name".into()),
            data: None,
            content_type: None,
            permissions: None,
            alternate_text: Some(vec![AlternateText {
                language: Some("en".into()),
                text: "Indirect".into(),
            }]),
            players: None,
            mh: None,
            be: None,
        }
    );
}

#[test]
fn resolves_indirect_permissions_players_and_mh_be() {
    let document = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /S /MCD /P 5 0 R /PL 6 0 R /MH 7 0 R /BE 8 0 R >>".into(),
        "<< /Type /MediaPermissions /TF (TEMPNEVER) >>".into(),
        "<< /Type /MediaPlayers /A [] >>".into(),
        "<< /BU (https://mh.example.com/) >>".into(),
        "<< /BU (https://be.example.com/) >>".into(),
    ]);
    assert_eq!(
        document
            .media_clip_detail(ObjectId::new(4, 0))
            .expect("reads indirect"),
        MediaClipDetail {
            object_type: None,
            kind: MediaClipKind::Data,
            name: None,
            data: None,
            content_type: None,
            permissions: Some(MediaPermissions {
                object_type: Some("MediaPermissions".into()),
                temporary_file: Some("TEMPNEVER".into()),
            }),
            alternate_text: None,
            players: Some(dictionary(vec![
                ("Type", Object::name("MediaPlayers")),
                ("A", Object::Array(Vec::new())),
            ])),
            mh: Some(dictionary(vec![(
                "BU",
                Object::string("https://mh.example.com/"),
            )])),
            be: Some(dictionary(vec![(
                "BU",
                Object::string("https://be.example.com/"),
            )])),
        }
    );
}

fn media_clip_document(clip: &str) -> Document {
    open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        clip.into(),
    ])
}

#[test]
fn rejects_malformed_media_clip_dictionaries() {
    for bad in [
        "42",
        "<< /Type /MediaClip /N (x) >>",
        "<< /S /XX >>",
        "<< /S 1 >>",
        "<< /Type /Other /S /MCD >>",
        "<< /Type 1 /S /MCD >>",
        "<< /S /MCD /N 1 >>",
        "<< /S /MCD /D 1 >>",
        "<< /S /MCS /D 1 >>",
        "<< /S /MCS /D 10 0 R >>",
        "<< /S /MCD /CT 1 >>",
        "<< /S /MCD /P 1 >>",
        "<< /S /MCD /P << /Type /Other >> >>",
        "<< /S /MCD /P << /Type 1 >> >>",
        "<< /S /MCD /P << /TF 1 >> >>",
        "<< /S /MCD /Alt 1 >>",
        "<< /S /MCD /Alt [(en)] >>",
        "<< /S /MCD /Alt [(en) 1] >>",
        "<< /S /MCD /Alt [1 (a)] >>",
        "<< /S /MCD /Alt [(en) (a) (en) (b)] >>",
        "<< /S /MCD /PL 1 >>",
        "<< /S /MCD /MH 1 >>",
        "<< /S /MCD /BE 1 >>",
        "<< /S /MCD /MH << /BU 1 >> >>",
        "<< /S /MCS /MH << /B 1 >> >>",
        "<< /S /MCS /BE << /E 1 >> >>",
        "<< /S /MCD /Length 3 >>\nstream\nabc\nendstream",
    ] {
        let result = media_clip_document(bad).media_clip_detail(ObjectId::new(4, 0));
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {bad}, got {result:?}"
        );
    }
}

#[test]
fn caps_media_clip_entries() {
    let long = format!("({})", "x".repeat(4097));
    let mut keys = String::new();
    for index in 0..4097 {
        keys.push_str(&format!("/K{index} 0 "));
    }
    let mut alt = String::new();
    for index in 0..2049 {
        alt.push_str(&format!("(en{index}) (text) "));
    }
    for bad in [
        format!("<< /S /MCD /N {long} >>"),
        format!("<< /S /MCD /CT {long} >>"),
        format!("<< /S /MCD /P << /TF {long} >> >>"),
        format!("<< /S /MCD /Alt [(en) {long}] >>"),
        format!("<< /S /MCD /Alt [{long} (text)] >>"),
        format!("<< /S /MCD {keys} >>"),
        format!("<< /S /MCD /P << {keys} >> >>"),
        format!("<< /S /MCD /PL << {keys} >> >>"),
        format!("<< /S /MCD /MH << {keys} >> >>"),
        format!("<< /S /MCD /BE << {keys} >> >>"),
        format!("<< /S /MCD /Alt [{alt}] >>"),
    ] {
        let result = media_clip_document(&bad).media_clip_detail(ObjectId::new(4, 0));
        assert!(
            matches!(result, Err(Error::TooMany { .. })),
            "expected too many for {bad}, got {result:?}"
        );
    }
}

#[test]
fn refuses_cyclic_and_deep_indirect_chains() {
    let cyclic = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /S /MCD /N 5 0 R >>".into(),
        "5 0 R".into(),
    ]);
    assert!(matches!(
        cyclic.media_clip_detail(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));

    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /S /MCD /N 5 0 R >>".into(),
    ];
    for index in 5..25 {
        objects.push(format!("{index} 0 R"));
    }
    objects.push("(deep)".into());
    let deep = open(&objects);
    assert!(matches!(
        deep.media_clip_detail(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));
}
