//! Sound object stream dictionary reads and authoring (§13.3, Table 305).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, SOUND_OBJECT_MAX_ENTRIES,
    SoundEncoding, SoundObject, Stream,
};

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

fn blank_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
    ])
}

fn sound_pdf(stream_body: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        stream_body.to_owned(),
    ])
}

fn edit_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 4 /Filter /FlateDecode \
         /Custom (keep) /Note 7 >>\nstream\nabcd\nendstream"
            .to_owned(),
    ])
}

fn params_with_entries(count: usize) -> Dictionary {
    let mut params = Dictionary::new();
    for index in 0..count {
        params.insert(format!("K{index}"), Object::Integer(index as i64));
    }
    params
}

fn base_sound() -> SoundObject {
    SoundObject {
        rate: 8000.0,
        channels: 1,
        bits_per_sample: 8,
        encoding: SoundEncoding::Raw,
        compression: None,
        compression_parameters: None,
    }
}

#[test]
fn reader_fills_table_305_defaults_and_reads_compression() {
    let defaults = sound_pdf("<< /Type /Sound /R 22050 /Length 0 >>\nstream\n\nendstream");
    let document = Document::open(defaults).expect("open");
    assert_eq!(
        document
            .sound_object(ObjectId::new(4, 0))
            .expect("sound object"),
        SoundObject {
            rate: 22050.0,
            channels: 1,
            bits_per_sample: 8,
            encoding: SoundEncoding::Raw,
            compression: None,
            compression_parameters: None,
        }
    );

    let mut params = Dictionary::new();
    params.insert("K", Object::Integer(42));
    params.insert("Name", Object::name("CCITT"));
    let full = sound_pdf(
        "<< /Type /Sound /R 44100.5 /C 2 /B 16 /E /muLaw /CO /CCITT \
         /CP << /K 42 /Name /CCITT >> /Length 0 >>\nstream\n\nendstream",
    );
    let document = Document::open(full).expect("open");
    assert_eq!(
        document
            .sound_object(ObjectId::new(4, 0))
            .expect("sound object"),
        SoundObject {
            rate: 44100.5,
            channels: 2,
            bits_per_sample: 16,
            encoding: SoundEncoding::MuLaw,
            compression: Some("CCITT".into()),
            compression_parameters: Some(params),
        }
    );

    let nulls = sound_pdf(
        "<< /Type /Sound /R 8000 /C null /B null /E null /CO null /CP null \
         /Length 0 >>\nstream\n\nendstream",
    );
    let document = Document::open(nulls).expect("open");
    assert_eq!(
        document
            .sound_object(ObjectId::new(4, 0))
            .expect("sound object"),
        base_sound()
    );
}

#[test]
fn reader_accepts_all_encoding_names() {
    for (name, encoding) in [
        ("Raw", SoundEncoding::Raw),
        ("Signed", SoundEncoding::Signed),
        ("muLaw", SoundEncoding::MuLaw),
        ("ALaw", SoundEncoding::ALaw),
    ] {
        let pdf = sound_pdf(&format!(
            "<< /Type /Sound /R 8000 /E /{name} /Length 0 >>\nstream\n\nendstream"
        ));
        let document = Document::open(pdf).expect("open");
        let sound = document
            .sound_object(ObjectId::new(4, 0))
            .expect("sound object");
        assert_eq!(sound.encoding, encoding);
        assert_eq!(sound.encoding.as_str(), name);
    }
}

#[test]
fn reader_rejects_malformed_sound_objects() {
    let cases = [
        "<< /R 8000 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /NotSound /R 8000 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 0 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R -8000 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R (fast) /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /C 0 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /C -1 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /C 1.5 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /B 0 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /B 16.0 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /E /Flac /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /E 1 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /CO 1 /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /CP [1] /Length 0 >>\nstream\n\nendstream",
    ];
    for body in cases {
        let document = Document::open(sound_pdf(body)).expect("open");
        assert!(
            matches!(
                document.sound_object(ObjectId::new(4, 0)),
                Err(Error::Malformed { .. })
            ),
            "stream {body} must be malformed"
        );
    }

    let document = Document::open(edit_fixture()).expect("open");
    assert!(matches!(
        document.sound_object(ObjectId::new(1, 0)),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn reader_caps_sound_object_compression_and_entries() {
    let long_name = format!(
        "<< /Type /Sound /R 8000 /CO /{} /Length 0 >>\nstream\n\nendstream",
        "A".repeat(4097)
    );
    let document = Document::open(sound_pdf(&long_name)).expect("open");
    assert!(matches!(
        document.sound_object(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));

    let mut params = String::new();
    for index in 0..=SOUND_OBJECT_MAX_ENTRIES {
        params.push_str(&format!(" /K{index} {index}"));
    }
    let full_params =
        format!("<< /Type /Sound /R 8000 /CP <<{params} >> /Length 0 >>\nstream\n\nendstream");
    let document = Document::open(sound_pdf(&full_params)).expect("open");
    assert!(matches!(
        document.sound_object(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));

    let mut extras = String::new();
    for index in 0..=SOUND_OBJECT_MAX_ENTRIES {
        extras.push_str(&format!(" /K{index} {index}"));
    }
    let full_dict = format!("<< /Type /Sound /R 8000 /Length 0{extras} >>\nstream\n\nendstream");
    let document = Document::open(sound_pdf(&full_dict)).expect("open");
    assert!(matches!(
        document.sound_object(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn authoring_round_trips_and_preserves_unrelated_keys_and_bytes() {
    let pdf = edit_fixture();
    let document = Document::open(pdf.clone()).expect("open");
    let mut edit = MutableDocument::new(document);
    let params = params_with_entries(3);
    let sound = SoundObject {
        rate: 44100.5,
        channels: 2,
        bits_per_sample: 16,
        encoding: SoundEncoding::MuLaw,
        compression: Some("CCITT".into()),
        compression_parameters: Some(params),
    };
    edit.set_sound_object(ObjectId::new(4, 0), &sound)
        .expect("set sound object");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&pdf), "an update appends");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .sound_object(ObjectId::new(4, 0))
            .expect("sound object"),
        sound
    );
    let Object::Stream(stream) = reopened.get_object(ObjectId::new(4, 0)).expect("stream") else {
        panic!("expected stream");
    };
    assert_eq!(stream.data(), b"abcd");
    let dict = stream.dict();
    assert_eq!(dict.get(b"Length").and_then(Object::as_integer), Some(4));
    assert_eq!(
        dict.get(b"Filter").and_then(Object::as_name),
        Some(b"FlateDecode".as_slice())
    );
    assert_eq!(
        dict.get(b"Custom")
            .and_then(|value| value.as_string().map(|s| s.as_bytes().to_vec())),
        Some(b"keep".to_vec())
    );
    assert_eq!(dict.get(b"Note").and_then(Object::as_integer), Some(7));
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(b"Sound".as_slice())
    );
    assert_eq!(dict.get(b"C").and_then(Object::as_integer), Some(2));
    assert_eq!(dict.get(b"B").and_then(Object::as_integer), Some(16));
    assert_eq!(
        dict.get(b"E").and_then(Object::as_name),
        Some(b"muLaw".as_slice())
    );

    let mut cleared = sound.clone();
    cleared.compression = None;
    cleared.compression_parameters = None;
    edit.set_sound_object(ObjectId::new(4, 0), &cleared)
        .expect("clear compression");
    let saved = edit.save_incremental().expect("save2");
    let reopened = Document::open(&saved[..]).expect("reopen2");
    assert_eq!(
        reopened
            .sound_object(ObjectId::new(4, 0))
            .expect("sound object"),
        cleared
    );
    let Object::Stream(stream) = reopened.get_object(ObjectId::new(4, 0)).expect("stream") else {
        panic!("expected stream");
    };
    assert!(!stream.dict().contains_key(b"CO"), "cleared /CO removed");
    assert!(!stream.dict().contains_key(b"CP"), "cleared /CP removed");
    assert_eq!(stream.data(), b"abcd");
    assert!(stream.dict().contains_key(b"Custom"));
    assert!(stream.dict().contains_key(b"Filter"));
}

#[test]
fn authoring_round_trips_every_encoding() {
    for encoding in [
        SoundEncoding::Raw,
        SoundEncoding::Signed,
        SoundEncoding::MuLaw,
        SoundEncoding::ALaw,
    ] {
        let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("open"));
        let mut sound = base_sound();
        sound.encoding = encoding;
        edit.set_sound_object(ObjectId::new(4, 0), &sound)
            .expect("set sound object");
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(saved).expect("reopen");
        assert_eq!(
            reopened
                .sound_object(ObjectId::new(4, 0))
                .expect("sound object")
                .encoding,
            encoding
        );
    }
}

#[test]
fn clear_sound_object_removes_modeled_entries_and_preserves_the_rest() {
    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("open"));
    edit.clear_sound_object(ObjectId::new(4, 0))
        .expect("clear sound object");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved).expect("reopen");
    assert!(matches!(
        reopened.sound_object(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));
    let Object::Stream(stream) = reopened.get_object(ObjectId::new(4, 0)).expect("stream") else {
        panic!("expected stream");
    };
    for key in [b"Type".as_slice(), b"R", b"C", b"B", b"E", b"CO", b"CP"] {
        assert!(
            !stream.dict().contains_key(key),
            "cleared {} removed",
            String::from_utf8_lossy(key)
        );
    }
    assert_eq!(stream.data(), b"abcd");
    assert_eq!(
        stream.dict().get(b"Length").and_then(Object::as_integer),
        Some(4)
    );
    assert!(stream.dict().contains_key(b"Filter"));
    assert!(stream.dict().contains_key(b"Custom"));
    assert!(stream.dict().contains_key(b"Note"));

    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("open"));
    assert!(edit.clear_sound_object(ObjectId::new(1, 0)).is_err());
    assert!(edit.clear_sound_object(ObjectId::new(99, 0)).is_err());
}

#[test]
fn validation_failures_leave_the_stream_unchanged() {
    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("open"));
    let before = edit.get_object(ObjectId::new(4, 0)).expect("before");
    let mut invalid = Vec::new();
    for rate in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        invalid.push(SoundObject {
            rate,
            ..base_sound()
        });
    }
    invalid.push(SoundObject {
        channels: 0,
        ..base_sound()
    });
    invalid.push(SoundObject {
        bits_per_sample: 0,
        ..base_sound()
    });
    invalid.push(SoundObject {
        compression: Some(String::new()),
        ..base_sound()
    });
    invalid.push(SoundObject {
        compression: Some("A".repeat(4097)),
        ..base_sound()
    });
    invalid.push(SoundObject {
        compression_parameters: Some(params_with_entries(SOUND_OBJECT_MAX_ENTRIES + 1)),
        ..base_sound()
    });
    for sound in &invalid {
        assert!(
            edit.set_sound_object(ObjectId::new(4, 0), sound).is_err(),
            "invalid sound object must be refused"
        );
        assert_eq!(
            edit.get_object(ObjectId::new(4, 0)).expect("after"),
            before,
            "a failed set must not change the stream"
        );
    }
    assert!(
        edit.set_sound_object(ObjectId::new(1, 0), &base_sound())
            .is_err()
    );
    assert!(
        edit.set_sound_object(ObjectId::new(99, 0), &base_sound())
            .is_err()
    );
    assert_eq!(edit.get_object(ObjectId::new(4, 0)).expect("after"), before);
    assert!(matches!(
        edit.set_sound_object(
            ObjectId::new(4, 0),
            &SoundObject {
                compression_parameters: Some(params_with_entries(SOUND_OBJECT_MAX_ENTRIES + 1)),
                ..base_sound()
            }
        ),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn authoring_refuses_to_grow_a_stream_dictionary_past_the_cap() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("open"));
    let dict = params_with_entries(SOUND_OBJECT_MAX_ENTRIES);
    let id = edit.add_object(Object::Stream(Stream::new(dict, b"abcd".to_vec())));
    let before = edit.get_object(id).expect("before");
    assert!(matches!(
        edit.set_sound_object(id, &base_sound()),
        Err(Error::TooMany { .. })
    ));
    assert_eq!(edit.get_object(id).expect("after"), before);
}
