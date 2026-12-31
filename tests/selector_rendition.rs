//! Reading and authoring selector rendition /R arrays (§13.2.3.3, Table 283).

use pdf2::{Document, Error, MutableDocument, Object, ObjectId, SelectorRendition};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

fn base_pdf(extras: &[String]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
    ];
    objects.extend(extras.iter().cloned());
    pdf(&objects)
}

fn read_selector(extras: &[&str], id: u32) -> Result<SelectorRendition, Error> {
    let owned: Vec<String> = extras.iter().map(|body| (*body).to_owned()).collect();
    let document = Document::open(base_pdf(&owned)).expect("opens");
    document.selector_rendition(ObjectId::new(id, 0))
}

fn assert_malformed(extras: &[&str]) {
    assert!(
        matches!(read_selector(extras, 4), Err(Error::Malformed { .. })),
        "expected malformed for {extras:?}"
    );
}

fn selector_pdf() -> Vec<u8> {
    base_pdf(&[
        "<< /Type /Rendition /S /SR /N (Selector) /R [5 0 R 6 0 R 6 0 R] >>".into(),
        "<< /Type /Rendition /S /MR /N (Clip) >>".into(),
        "<< /Type /Rendition /S /SR /R [7 0 R] >>".into(),
        "<< /Type /Rendition /S /MR /N (Nested) >>".into(),
        "<< /Type /Rendition /S /SR /R [] >>".into(),
        "<< /Type /Rendition /S /SR /R [8 0 R] >>".into(),
        "<< /Type /Rendition /S /SR /R 11 0 R >>".into(),
        "[5 0 R]".into(),
        "5 0 R".into(),
        "<< /Type /Rendition /S /MR /Length 3 >>\nstream\nabc\nendstream".into(),
    ])
}

#[test]
fn reads_selector_renditions_with_nested_and_empty_arrays() {
    let document = Document::open(selector_pdf()).expect("opens");
    assert_eq!(
        document
            .selector_rendition(ObjectId::new(4, 0))
            .expect("selector"),
        SelectorRendition {
            renditions: vec![
                ObjectId::new(5, 0),
                ObjectId::new(6, 0),
                ObjectId::new(6, 0),
            ],
        }
    );
    assert_eq!(
        document
            .selector_rendition(ObjectId::new(8, 0))
            .expect("empty selector"),
        SelectorRendition {
            renditions: Vec::new(),
        }
    );
    assert_eq!(
        document
            .selector_rendition(ObjectId::new(9, 0))
            .expect("nested empty selector"),
        SelectorRendition {
            renditions: vec![ObjectId::new(8, 0)],
        }
    );
    assert_eq!(
        document
            .selector_rendition(ObjectId::new(10, 0))
            .expect("indirect array"),
        SelectorRendition {
            renditions: vec![ObjectId::new(5, 0)],
        }
    );
    // Object 12 is an indirect chain to 5 0 R; the resolved target is returned.
    let chained = base_pdf(&[
        "<< /Type /Rendition /S /SR /R [6 0 R 8 0 R] >>".into(),
        "<< /Type /Rendition /S /MR >>".into(),
        "5 0 R".into(),
        "<< /Type /Rendition /S /MR /Length 4 >>\nstream\nclip\nendstream".into(),
        "<< /Type /Rendition /S /SR /R [7 0 R] >>".into(),
    ]);
    let document = Document::open(chained).expect("opens");
    assert_eq!(
        document
            .selector_rendition(ObjectId::new(4, 0))
            .expect("chained"),
        SelectorRendition {
            renditions: vec![ObjectId::new(5, 0), ObjectId::new(8, 0)],
        }
    );
}

#[test]
fn malformed_selector_renditions_are_refused() {
    assert_malformed(&["42"]);
    assert_malformed(&["<< /R [] >>"]);
    assert_malformed(&["<< /S /MR /R [] >>"]);
    assert_malformed(&["<< /S /Foo /R [] >>"]);
    assert_malformed(&["<< /S 7 /R [] >>"]);
    assert_malformed(&["<< /S /SR >>"]);
    assert_malformed(&["<< /S /SR /R 5 >>"]);
    assert_malformed(&["<< /S /SR /R (x) >>"]);
    assert_malformed(&["<< /S /SR /R null >>"]);
    assert_malformed(&["<< /S /SR /R [<< /S /MR >>] >>"]);
    assert_malformed(&["<< /S /SR /R [5] >>"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "42"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "<< /S /Foo >>"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "<< >>"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "<< /S 1 >>"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "<< /S /SR /R 7 >>"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "<< /S /SR /R [6 0 R] >>", "42"]);
    assert_malformed(&["<< /S /SR /R [4 0 R] >>"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "<< /S /SR /R [4 0 R] >>"]);
    assert_malformed(&["<< /S /SR /R [5 0 R] >>", "6 0 R", "5 0 R"]);
}

#[test]
fn selector_rendition_caps_and_depth_are_enforced() {
    let media = "<< /S /MR >>".to_owned();
    let mut entries = String::new();
    for _ in 0..=4096 {
        entries.push_str("5 0 R ");
    }
    let too_many = format!("<< /S /SR /R [{entries}] >>");
    assert!(matches!(
        read_selector(&[too_many.as_str(), media.as_str()], 4),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    // A chain of 66 selector objects puts the last one past depth 64.
    let mut chain = Vec::new();
    for index in 4..=68 {
        chain.push(format!("<< /S /SR /R [{} 0 R] >>", index + 1));
    }
    chain.push("<< /S /SR /R [] >>".into());
    let refs: Vec<&str> = chain.iter().map(String::as_str).collect();
    assert!(matches!(
        read_selector(&refs, 4),
        Err(Error::Malformed { .. })
    ));

    // 4096 references to a selector with 16 entries visits 69 632 entries.
    let mut nested_entries = String::new();
    for _ in 0..16 {
        nested_entries.push_str("5 0 R ");
    }
    let nested = format!("<< /S /SR /R [{nested_entries}] >>");
    let mut roots = String::new();
    for _ in 0..4096 {
        roots.push_str("6 0 R ");
    }
    let root = format!("<< /S /SR /R [{roots}] >>");
    assert!(matches!(
        read_selector(&[root.as_str(), media.as_str(), nested.as_str()], 4),
        Err(Error::TooMany { limit: 65536, .. })
    ));

    let mut entries = String::new();
    for index in 0..4095 {
        entries.push_str(&format!("/K{index} 0 "));
    }
    let full = format!("<< /S /SR /R [] {entries}>>");
    assert!(matches!(
        read_selector(&[full.as_str()], 4),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}

fn editable_pdf() -> Vec<u8> {
    base_pdf(&[
        "<< /Type /Rendition /S /SR /N (Keep) /MH true /R [5 0 R] >>".into(),
        "<< /Type /Rendition /S /MR /N (Clip) >>".into(),
        "<< /Type /Rendition /S /SR /R [] >>".into(),
        "<< /Type /Rendition /S /MR >>".into(),
        "<< /Type /Rendition /S /MR /N (Media) /R [5 0 R] >>".into(),
        "<< /Type /Rendition /S /MR /Length 4 >>\nstream\nkeep\nendstream".into(),
        "42".into(),
        "<< /S /Foo >>".into(),
        "<< /S /SR /R [4 0 R] >>".into(),
        "<< /S /SR /R [14 0 R] >>".into(),
        "<< /S /SR /R [13 0 R] >>".into(),
    ])
}

fn object(document: &Document, number: u32) -> Object {
    document
        .get_object(ObjectId::new(number, 0))
        .expect("object")
}

#[test]
fn set_and_clear_round_trip_and_preserve_unrelated_keys() {
    let mut edit = MutableDocument::new(Document::open(editable_pdf()).expect("opens"));
    edit.set_selector_rendition(
        ObjectId::new(4, 0),
        &[ObjectId::new(5, 0), ObjectId::new(6, 0)],
    )
    .expect("set");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .selector_rendition(ObjectId::new(4, 0))
            .expect("reads"),
        SelectorRendition {
            renditions: vec![ObjectId::new(5, 0), ObjectId::new(6, 0)],
        }
    );
    let dict = object(&reopened, 4);
    let dict = dict.as_dict().expect("dictionary");
    assert_eq!(dict.get(b"S"), Some(&Object::name("SR")));
    assert!(matches!(
        dict.get(b"N"),
        Some(Object::String(text)) if text.text_value() == "Keep"
    ));
    assert_eq!(dict.get(b"MH"), Some(&Object::Boolean(true)));
    assert_eq!(dict.get(b"Type"), Some(&Object::name("Rendition")));

    let mut edit = MutableDocument::new(reopened);
    edit.set_selector_rendition(ObjectId::new(4, 0), &[])
        .expect("empty");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert!(
        reopened
            .selector_rendition(ObjectId::new(4, 0))
            .expect("empty")
            .renditions
            .is_empty()
    );

    let mut edit = MutableDocument::new(reopened);
    edit.set_selector_rendition(
        ObjectId::new(4, 0),
        &[ObjectId::new(5, 0), ObjectId::new(6, 0)],
    )
    .expect("set again");
    edit.clear_selector_rendition(ObjectId::new(4, 0))
        .expect("clear");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert!(matches!(
        reopened.selector_rendition(ObjectId::new(4, 0)),
        Err(Error::Malformed { .. })
    ));
    let dict = object(&reopened, 4);
    let dict = dict.as_dict().expect("dictionary");
    assert_eq!(dict.get(b"S"), None);
    assert_eq!(dict.get(b"R"), None);
    assert!(matches!(
        dict.get(b"N"),
        Some(Object::String(text)) if text.text_value() == "Keep"
    ));
    assert_eq!(dict.get(b"MH"), Some(&Object::Boolean(true)));
    assert_eq!(dict.get(b"Type"), Some(&Object::name("Rendition")));
}

#[test]
fn clear_leaves_non_selector_renditions_and_streams_intact() {
    let original = Document::open(editable_pdf()).expect("opens");
    let media_before = object(&original, 8);
    let stream_before = object(&original, 9);
    let mut edit = MutableDocument::new(original);
    edit.clear_selector_rendition(ObjectId::new(8, 0))
        .expect("media no-op");
    edit.set_selector_rendition(ObjectId::new(9, 0), &[ObjectId::new(5, 0)])
        .expect("set stream selector");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(object(&reopened, 8), media_before);
    assert_eq!(
        reopened
            .selector_rendition(ObjectId::new(9, 0))
            .expect("stream selector")
            .renditions,
        vec![ObjectId::new(5, 0)]
    );
    let stream = object(&reopened, 9);
    let stream = stream.as_stream().expect("stream preserved");
    assert_eq!(stream.data(), b"keep");
    assert_eq!(stream.dict().get(b"S"), Some(&Object::name("SR")));

    let mut edit = MutableDocument::new(reopened);
    edit.clear_selector_rendition(ObjectId::new(9, 0))
        .expect("clear stream");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let stream = object(&reopened, 9);
    let stream = stream.as_stream().expect("stream preserved");
    assert_eq!(stream.data(), b"keep");
    assert_eq!(stream.dict().get(b"S"), None);
    assert_eq!(stream.dict().get(b"R"), None);
    assert_eq!(stream_before.as_stream().expect("stream").data(), b"keep");
}

#[test]
fn set_selector_rendition_refuses_invalid_targets_before_mutating() {
    let original = Document::open(editable_pdf()).expect("opens");
    let before = object(&original, 4);
    let bad_targets = [
        vec![ObjectId::new(99, 0)],
        vec![ObjectId::new(11, 0)],
        vec![ObjectId::new(12, 0)],
        vec![ObjectId::new(4, 0)],
        vec![ObjectId::new(13, 0)],
        vec![ObjectId::new(10, 0)],
    ];
    for targets in bad_targets {
        let mut edit = MutableDocument::new(Document::open(editable_pdf()).expect("opens"));
        assert!(
            edit.set_selector_rendition(ObjectId::new(4, 0), &targets)
                .is_err(),
            "expected refusal for {targets:?}"
        );
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        assert_eq!(object(&reopened, 4), before);
    }

    let mut edit = MutableDocument::new(Document::open(editable_pdf()).expect("opens"));
    let too_many = alloc_vec(4097, ObjectId::new(5, 0));
    assert!(matches!(
        edit.set_selector_rendition(ObjectId::new(4, 0), &too_many),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(matches!(
        edit.set_selector_rendition(ObjectId::new(10, 0), &[ObjectId::new(5, 0)]),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_selector_rendition(ObjectId::new(99, 0), &[ObjectId::new(5, 0)]),
        Err(Error::Malformed { .. })
    ));
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(object(&reopened, 4), before);
}

fn alloc_vec(size: usize, value: ObjectId) -> Vec<ObjectId> {
    let mut out = Vec::with_capacity(size);
    for _ in 0..size {
        out.push(value);
    }
    out
}
