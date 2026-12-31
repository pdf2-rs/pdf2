//! Stream external-file dictionary entry reads and authoring (§7.3.8.1,
//! Table 5).

use pdf2::{
    Dictionary, Document, EXTERNAL_STREAM_FILE_MAX_ENTRIES, Error, ExternalStreamFile, Filter,
    FilterSpec, MutableDocument, Object, ObjectId,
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

fn base_objects(stream_body: &str) -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        stream_body.to_owned(),
    ]
}

fn pdf_with_stream(stream_body: &str) -> Vec<u8> {
    build_pdf(&base_objects(stream_body))
}

fn edit_fixture() -> Vec<u8> {
    pdf_with_stream(
        "<< /Length 4 /Filter /FlateDecode /Custom (keep) /Note 7 \
         /F (external.bin) /FFilter [/FlateDecode /ASCIIHexDecode] \
         /FDecodeParms [<< /Predictor 12 /Columns 4 >> null] /DL 42 >>\nstream\nabcd\nendstream",
    )
}

fn base_file() -> ExternalStreamFile {
    ExternalStreamFile {
        file: "external.bin".into(),
        filters: Vec::new(),
        length: None,
    }
}

#[test]
fn reader_reads_all_entries_and_defaults() {
    let document = Document::open(edit_fixture()).expect("open");
    let mut params = Dictionary::new();
    params.insert("Predictor", Object::Integer(12));
    params.insert("Columns", Object::Integer(4));
    assert_eq!(
        document
            .stream_external_file(ObjectId::new(4, 0))
            .expect("external file"),
        ExternalStreamFile {
            file: "external.bin".into(),
            filters: vec![
                FilterSpec {
                    filter: Filter::FlateDecode,
                    parms: Some(params),
                },
                FilterSpec {
                    filter: Filter::AsciiHexDecode,
                    parms: None,
                },
            ],
            length: Some(42),
        }
    );

    let minimal = pdf_with_stream("<< /Length 0 /F (only.bin) >>\nstream\n\nendstream");
    let document = Document::open(minimal).expect("open minimal");
    assert_eq!(
        document
            .stream_external_file(ObjectId::new(4, 0))
            .expect("minimal"),
        ExternalStreamFile {
            file: "only.bin".into(),
            filters: Vec::new(),
            length: None,
        }
    );

    let single = pdf_with_stream(
        "<< /Length 0 /F (one.bin) /FFilter /LZWDecode \
         /FDecodeParms << /EarlyChange 0 >> /DL null >>\nstream\n\nendstream",
    );
    let document = Document::open(single).expect("open single");
    let external = document
        .stream_external_file(ObjectId::new(4, 0))
        .expect("single");
    assert_eq!(external.file, "one.bin");
    assert_eq!(external.length, None);
    assert_eq!(external.filters.len(), 1);
    assert_eq!(external.filters[0].filter, Filter::LzwDecode);
    assert_eq!(
        external.filters[0]
            .parms
            .as_ref()
            .and_then(|parms| parms.get(b"EarlyChange"))
            .and_then(Object::as_integer),
        Some(0)
    );
}

#[test]
fn reader_resolves_file_spec_dictionary_and_indirect_entries() {
    let dict_f = pdf_with_stream(
        "<< /Length 0 /F << /UF (preferred.bin) /F (fallback.bin) >> >>\nstream\n\nendstream",
    );
    let document = Document::open(dict_f).expect("open");
    assert_eq!(
        document
            .stream_external_file(ObjectId::new(4, 0))
            .expect("dict file spec")
            .file,
        "preferred.bin"
    );

    let fallback =
        pdf_with_stream("<< /Length 0 /F << /F (fallback.bin) >> >>\nstream\n\nendstream");
    let document = Document::open(fallback).expect("open");
    assert_eq!(
        document
            .stream_external_file(ObjectId::new(4, 0))
            .expect("fallback")
            .file,
        "fallback.bin"
    );

    let indirect = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Length 0 /F 5 0 R /FFilter 6 0 R /FDecodeParms 7 0 R /DL 8 0 R >>\nstream\n\nendstream"
            .to_owned(),
        "(indirect.bin)".to_owned(),
        "[/FlateDecode]".to_owned(),
        "[<< /Predictor 2 >>]".to_owned(),
        "99".to_owned(),
    ]);
    let document = Document::open(indirect).expect("open indirect");
    let external = document
        .stream_external_file(ObjectId::new(4, 0))
        .expect("indirect");
    assert_eq!(external.file, "indirect.bin");
    assert_eq!(external.length, Some(99));
    assert_eq!(external.filters.len(), 1);
    assert_eq!(external.filters[0].filter, Filter::FlateDecode);
    assert_eq!(
        external.filters[0]
            .parms
            .as_ref()
            .and_then(|parms| parms.get(b"Predictor"))
            .and_then(Object::as_integer),
        Some(2)
    );
}

#[test]
fn reader_rejects_malformed_and_oversized_external_entries() {
    let cases = [
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /Length 0 /F () >>\nstream\n\nendstream",
        "<< /Length 0 /F 1 >>\nstream\n\nendstream",
        "<< /Length 0 /F [(x)] >>\nstream\n\nendstream",
        "<< /Length 0 /F << /UF 1 >> >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /FFilter /Bogus >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /FFilter [1] >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /FFilter /FlateDecode /FDecodeParms [1] >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /FFilter /FlateDecode /FDecodeParms << /Predictor 99 >> >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /FFilter /ASCIIHexDecode /FDecodeParms << /Predictor 99 >> >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /FFilter /FlateDecode /FDecodeParms << /Predictor (twelve) >> >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /FFilter /LZWDecode /FDecodeParms << /EarlyChange 2 >> >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /DL -1 >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /DL 1.5 >>\nstream\n\nendstream",
        "<< /Length 0 /F (x) /DL (many) >>\nstream\n\nendstream",
    ];
    for body in cases {
        let document = Document::open(pdf_with_stream(body)).expect("open");
        assert!(
            matches!(
                document.stream_external_file(ObjectId::new(4, 0)),
                Err(Error::Malformed { .. })
            ),
            "stream {body} must be malformed"
        );
    }

    let document = Document::open(edit_fixture()).expect("open");
    assert!(matches!(
        document.stream_external_file(ObjectId::new(1, 0)),
        Err(Error::Malformed { .. })
    ));

    let mut filters = String::from("<< /Length 0 /F (x) /FFilter [");
    for _ in 0..=64 {
        filters.push_str("/FlateDecode ");
    }
    filters.push_str("] >>\nstream\n\nendstream");
    let document = Document::open(pdf_with_stream(&filters)).expect("open");
    assert!(matches!(
        document.stream_external_file(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));

    let mut parms = String::from("<<");
    for index in 0..=EXTERNAL_STREAM_FILE_MAX_ENTRIES {
        parms.push_str(&format!(" /K{index} {index}"));
    }
    parms.push_str(" >>");
    let body = format!(
        "<< /Length 0 /F (x) /FFilter /FlateDecode /FDecodeParms {parms} >>\nstream\n\nendstream"
    );
    let document = Document::open(pdf_with_stream(&body)).expect("open");
    assert!(matches!(
        document.stream_external_file(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));

    let mut extras = String::new();
    for index in 0..=EXTERNAL_STREAM_FILE_MAX_ENTRIES {
        extras.push_str(&format!(" /K{index} {index}"));
    }
    let body = format!("<< /Length 0 /F (x){extras} >>\nstream\n\nendstream");
    let document = Document::open(pdf_with_stream(&body)).expect("open");
    assert!(matches!(
        document.stream_external_file(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn authoring_round_trips_and_preserves_unrelated_keys_and_bytes() {
    let pdf = edit_fixture();
    let document = Document::open(pdf.clone()).expect("open");
    let mut edit = MutableDocument::new(document);
    let mut params = Dictionary::new();
    params.insert("Predictor", Object::Integer(15));
    params.insert("Columns", Object::Integer(8));
    let file = ExternalStreamFile {
        file: "replacement.dat".into(),
        filters: vec![
            FilterSpec {
                filter: Filter::FlateDecode,
                parms: Some(params),
            },
            FilterSpec {
                filter: Filter::RunLengthDecode,
                parms: None,
            },
        ],
        length: Some(1234),
    };
    edit.set_stream_external_file(ObjectId::new(4, 0), Some(&file))
        .expect("set external file");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&pdf), "an update appends");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .stream_external_file(ObjectId::new(4, 0))
            .expect("external"),
        file
    );
    let Object::Stream(stream) = reopened.get_object(ObjectId::new(4, 0)).expect("stream") else {
        panic!("expected stream");
    };
    assert_eq!(stream.data(), b"abcd");
    let dict = stream.dict();
    assert_eq!(dict.get(b"Length").and_then(Object::as_integer), Some(4));
    assert_eq!(
        dict.get(b"Custom")
            .and_then(|value| value.as_string().map(|s| s.as_bytes().to_vec())),
        Some(b"keep".to_vec())
    );
    assert_eq!(dict.get(b"Note").and_then(Object::as_integer), Some(7));
    assert_eq!(
        dict.get(b"Filter").and_then(Object::as_name),
        Some(b"FlateDecode".as_slice())
    );

    let single = ExternalStreamFile {
        file: "single.bin".into(),
        filters: vec![FilterSpec {
            filter: Filter::LzwDecode,
            parms: None,
        }],
        length: None,
    };
    edit.set_stream_external_file(ObjectId::new(4, 0), &single)
        .expect("set single");
    let saved = edit.save_incremental().expect("save2");
    let reopened = Document::open(&saved[..]).expect("reopen2");
    assert_eq!(
        reopened
            .stream_external_file(ObjectId::new(4, 0))
            .expect("single"),
        single
    );
    let Object::Stream(stream) = reopened.get_object(ObjectId::new(4, 0)).expect("stream") else {
        panic!("expected stream");
    };
    let dict = stream.dict();
    assert_eq!(
        dict.get(b"FFilter").and_then(Object::as_name),
        Some(b"LZWDecode".as_slice())
    );
    assert!(!dict.contains_key(b"FDecodeParms"));
    assert!(!dict.contains_key(b"DL"));
    assert!(dict.contains_key(b"Custom"));
    assert_eq!(stream.data(), b"abcd");
}

#[test]
fn clear_removes_only_external_file_entries() {
    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("open"));
    edit.clear_stream_external_file(ObjectId::new(4, 0))
        .expect("clear");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved).expect("reopen");
    assert!(matches!(
        reopened.stream_external_file(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));
    let Object::Stream(stream) = reopened.get_object(ObjectId::new(4, 0)).expect("stream") else {
        panic!("expected stream");
    };
    for key in [b"F".as_slice(), b"FFilter", b"FDecodeParms", b"DL"] {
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

    let mut through_setter = MutableDocument::new(Document::open(edit_fixture()).expect("open2"));
    through_setter
        .set_stream_external_file(ObjectId::new(4, 0), None)
        .expect("clear via setter");
    let reopened =
        Document::open(through_setter.save_incremental().expect("save2")).expect("reopen2");
    assert!(matches!(
        reopened.stream_external_file(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));

    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("open3"));
    assert!(
        edit.clear_stream_external_file(ObjectId::new(1, 0))
            .is_err()
    );
    assert!(
        edit.clear_stream_external_file(ObjectId::new(99, 0))
            .is_err()
    );
}

#[test]
fn validation_failures_leave_the_stream_unchanged() {
    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("open"));
    let before = edit.get_object(ObjectId::new(4, 0)).expect("before");
    let mut params_over_cap = Dictionary::new();
    for index in 0..=EXTERNAL_STREAM_FILE_MAX_ENTRIES {
        params_over_cap.insert(format!("K{index}"), Object::Integer(index as i64));
    }
    let mut too_many_filters = Vec::new();
    for _ in 0..=64 {
        too_many_filters.push(FilterSpec {
            filter: Filter::FlateDecode,
            parms: None,
        });
    }
    let invalid = [
        ExternalStreamFile {
            file: String::new(),
            ..base_file()
        },
        ExternalStreamFile {
            file: "A".repeat(4097),
            ..base_file()
        },
        ExternalStreamFile {
            filters: too_many_filters,
            ..base_file()
        },
        ExternalStreamFile {
            filters: vec![FilterSpec {
                filter: Filter::FlateDecode,
                parms: Some({
                    let mut parms = Dictionary::new();
                    parms.insert("Predictor", Object::Integer(99));
                    parms
                }),
            }],
            ..base_file()
        },
        ExternalStreamFile {
            filters: vec![FilterSpec {
                filter: Filter::LzwDecode,
                parms: Some({
                    let mut parms = Dictionary::new();
                    parms.insert("EarlyChange", Object::Integer(2));
                    parms
                }),
            }],
            ..base_file()
        },
        ExternalStreamFile {
            filters: vec![FilterSpec {
                filter: Filter::FlateDecode,
                parms: Some(params_over_cap),
            }],
            ..base_file()
        },
        ExternalStreamFile {
            length: Some(-1),
            ..base_file()
        },
    ];
    for file in &invalid {
        assert!(
            edit.set_stream_external_file(ObjectId::new(4, 0), file)
                .is_err(),
            "invalid external stream file must be refused"
        );
        assert_eq!(
            edit.get_object(ObjectId::new(4, 0)).expect("after"),
            before,
            "a failed set must not change the stream"
        );
    }
    assert!(
        edit.set_stream_external_file(ObjectId::new(1, 0), &base_file())
            .is_err()
    );
    assert!(
        edit.set_stream_external_file(ObjectId::new(99, 0), &base_file())
            .is_err()
    );
    assert_eq!(edit.get_object(ObjectId::new(4, 0)).expect("after"), before);
}

#[test]
fn authoring_refuses_an_oversized_stream_dictionary() {
    let mut extras = String::new();
    for index in 0..EXTERNAL_STREAM_FILE_MAX_ENTRIES {
        extras.push_str(&format!(" /K{index} {index}"));
    }
    let body = format!("<< /Length 0{extras} >>\nstream\n\nendstream");
    let mut edit = MutableDocument::new(Document::open(pdf_with_stream(&body)).expect("open"));
    let before = edit.get_object(ObjectId::new(4, 0)).expect("before");
    assert!(matches!(
        edit.set_stream_external_file(ObjectId::new(4, 0), &base_file()),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        edit.clear_stream_external_file(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
    assert_eq!(edit.get_object(ObjectId::new(4, 0)).expect("after"), before);
}
