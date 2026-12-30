//! Named appearance streams in the catalog `/Names /AP` name tree.

use pdf2::{Document, Error, MutableDocument, NamedAppearanceStream, ObjectId};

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

fn form(data: &str) -> String {
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

fn pages_objects() -> [String; 2] {
    [
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]
}

#[test]
fn reads_sorted_named_appearance_streams_across_indirect_kids() {
    let [pages, page] = pages_objects();
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".into(),
        pages,
        page,
        "<< /AP 5 0 R >>".into(),
        "<< /Kids [6 0 R 8 0 R] >>".into(),
        "<< /Names 7 0 R >>".into(),
        "[(a) 10 0 R (b) 11 0 R]".into(),
        "<< /Names [9 0 R 12 0 R (d) 13 0 R] >>".into(),
        "(c)".into(),
        form("aaa"),
        form("bbb"),
        form("ccc"),
        form("ddd"),
    ]);
    let document = Document::open(bytes).expect("opens");
    let streams = document.named_appearance_streams().expect("streams");
    let names: Vec<&str> = streams.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "d"]);
    let ids: Vec<ObjectId> = streams.iter().map(|entry| entry.id).collect();
    assert_eq!(
        ids,
        [
            ObjectId::new(10, 0),
            ObjectId::new(11, 0),
            ObjectId::new(12, 0),
            ObjectId::new(13, 0),
        ]
    );
    assert_eq!(
        document
            .named_appearance_stream("c")
            .expect("lookup")
            .expect("present")
            .id,
        ObjectId::new(12, 0)
    );
    assert!(
        document
            .named_appearance_stream("missing")
            .expect("lookup")
            .is_none()
    );
    assert_eq!(
        document
            .named_appearance_stream_data(&streams[2])
            .expect("payload"),
        b"ccc"
    );
}

#[test]
fn absent_named_appearance_tree_reads_empty() {
    let [pages, page] = pages_objects();
    let cases = [
        vec![
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            pages.clone(),
            page.clone(),
        ],
        vec![
            "<< /Type /Catalog /Pages 2 0 R /Names << >> >>".into(),
            pages.clone(),
            page.clone(),
        ],
        vec![
            "<< /Type /Catalog /Pages 2 0 R /Names << /AP null >> >>".into(),
            pages,
            page,
        ],
    ];
    for objects in cases {
        let document = Document::open(pdf(&objects)).expect("opens");
        assert!(
            document
                .named_appearance_streams()
                .expect("streams")
                .is_empty()
        );
        assert!(
            document
                .named_appearance_stream("missing")
                .expect("lookup")
                .is_none()
        );
    }
}

fn read_tree(entries: &[&str]) -> Result<Vec<NamedAppearanceStream>, Error> {
    let [pages, page] = pages_objects();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Names << /AP 4 0 R >> >>".to_owned(),
        pages,
        page,
    ];
    objects.extend(entries.iter().map(|body| (*body).to_owned()));
    let document = Document::open(pdf(&objects)).expect("opens");
    document.named_appearance_streams()
}

fn assert_malformed(entries: &[&str]) {
    assert!(
        matches!(read_tree(entries), Err(Error::Malformed { .. })),
        "expected malformed for {entries:?}"
    );
}

#[test]
fn malformed_named_appearance_tree_is_refused() {
    assert_malformed(&["42"]);
    let not_array = ["<< /Names 5 0 R >>", "42"];
    assert_malformed(&not_array);
    let f = form("x");
    let odd = ["<< /Names [(a) 5 0 R (b)] >>", f.as_str()];
    assert_malformed(&odd);
    let non_string_key = ["<< /Names [/a 5 0 R] >>", f.as_str()];
    assert_malformed(&non_string_key);
    assert_malformed(&["<< /Names [(a) << /X 1 >>] >>"]);
    let not_stream = ["<< /Names [(a) 5 0 R] >>", "<< /X 1 >>"];
    assert_malformed(&not_stream);
    let bad_kid = ["<< /Kids [5 0 R] >>", "42"];
    assert_malformed(&bad_kid);
    assert_malformed(&["<< /Kids [4 0 R] >>"]);
    let unsorted = ["<< /Names [(b) 5 0 R (a) 5 0 R] >>", f.as_str()];
    assert_malformed(&unsorted);
    let duplicate = ["<< /Names [(a) 5 0 R (a) 5 0 R] >>", f.as_str()];
    assert_malformed(&duplicate);
    let long = "x".repeat(4097);
    let long_node = format!("<< /Names [({long}) 5 0 R] >>");
    assert!(matches!(
        read_tree(&[long_node.as_str(), f.as_str()]),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let [pages, page] = pages_objects();
    let names_not_dict = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".into(),
        pages,
        page,
        "42".into(),
    ]);
    let document = Document::open(names_not_dict).expect("opens");
    assert!(matches!(
        document.named_appearance_streams(),
        Err(Error::Malformed { .. })
    ));
}

fn editable_base() -> Vec<u8> {
    let [pages, page] = pages_objects();
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".into(),
        pages,
        page,
        "<< /Dests << /Names [(Go) [3 0 R /Fit]] >> /EmbeddedFiles << /Names [(a.txt) 7 0 R] >> /JavaScript << /Names [] >> /AP << /Names [(Old) 5 0 R] >> /Custom (keep) >>".into(),
        form("one"),
        form("two"),
        "<< /Type /Filespec /F (a.txt) >>".into(),
    ])
}

#[test]
fn set_and_clear_round_trip_and_preserve_sibling_names() {
    let mut edit = MutableDocument::new(Document::open(editable_base()).expect("opens"));
    edit.set_named_appearance_stream("Button", ObjectId::new(6, 0))
        .expect("set Button");
    edit.set_named_appearance_stream("Alpha", ObjectId::new(5, 0))
        .expect("set Alpha");
    edit.set_named_appearance_stream("Button", ObjectId::new(6, 0))
        .expect("replace Button");
    edit.clear_named_appearance_stream("Old")
        .expect("clear Old");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let streams = reopened.named_appearance_streams().expect("streams");
    assert_eq!(
        streams,
        vec![
            NamedAppearanceStream {
                name: "Alpha".into(),
                id: ObjectId::new(5, 0),
            },
            NamedAppearanceStream {
                name: "Button".into(),
                id: ObjectId::new(6, 0),
            },
        ]
    );
    assert_eq!(
        reopened
            .named_appearance_stream_data(&streams[1])
            .expect("payload"),
        b"two"
    );
    let catalog = reopened.catalog_dict().expect("catalog");
    let names = catalog
        .get(b"Names")
        .and_then(pdf2::Object::as_dict)
        .expect("names dictionary");
    let keys: [&[u8]; 4] = [b"Dests", b"EmbeddedFiles", b"JavaScript", b"Custom"];
    for key in keys {
        assert!(names.get(key).is_some(), "missing /Names /{key:?}");
    }
    assert!(
        reopened
            .named_destination("Go")
            .expect("named destination")
            .is_some()
    );
    assert_eq!(reopened.embedded_files().expect("embedded files").len(), 1);

    let mut cleared = MutableDocument::new(reopened);
    cleared
        .clear_named_appearance_stream("Alpha")
        .expect("clear Alpha");
    let saved = cleared.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.named_appearance_streams().expect("streams").len(),
        1
    );
    let mut cleared = MutableDocument::new(reopened);
    cleared
        .clear_named_appearance_stream("Button")
        .expect("clear Button");
    cleared
        .clear_named_appearance_stream("Missing")
        .expect("absent clear is a no-op");
    let saved = cleared.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(
        reopened
            .named_appearance_streams()
            .expect("streams")
            .is_empty()
    );
    let catalog = reopened.catalog_dict().expect("catalog");
    let names = catalog
        .get(b"Names")
        .and_then(pdf2::Object::as_dict)
        .expect("names dictionary");
    assert!(names.get(b"AP").is_none());
    assert!(names.get(b"Dests").is_some());

    let [pages, page] = pages_objects();
    let solo = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        pages,
        page,
        form("solo"),
    ]);
    let mut edit = MutableDocument::new(Document::open(solo).expect("opens"));
    edit.set_named_appearance_stream("solo", ObjectId::new(4, 0))
        .expect("set solo");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .named_appearance_stream("solo")
            .expect("lookup")
            .expect("present")
            .id,
        ObjectId::new(4, 0)
    );
    let mut cleared = MutableDocument::new(reopened);
    cleared
        .clear_named_appearance_stream("solo")
        .expect("clear solo");
    let saved = cleared.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(
        reopened
            .catalog_dict()
            .expect("catalog")
            .get(b"Names")
            .is_none(),
        "an empty /Names dictionary is pruned"
    );
}

#[test]
fn setter_refuses_bad_entries_atomically() {
    let mut edit = MutableDocument::new(Document::open(editable_base()).expect("opens"));
    assert!(matches!(
        edit.set_named_appearance_stream("", ObjectId::new(5, 0)),
        Err(Error::Malformed { .. })
    ));
    let long = "x".repeat(4097);
    assert!(matches!(
        edit.set_named_appearance_stream(&long, ObjectId::new(5, 0)),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(matches!(
        edit.set_named_appearance_stream("bad", ObjectId::new(1, 0)),
        Err(Error::Malformed { .. })
    ));
    assert!(
        edit.set_named_appearance_stream("missing", ObjectId::new(99, 0))
            .is_err()
    );
    assert!(matches!(
        edit.clear_named_appearance_stream(""),
        Err(Error::Malformed { .. })
    ));
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.named_appearance_streams().expect("streams"),
        vec![NamedAppearanceStream {
            name: "Old".into(),
            id: ObjectId::new(5, 0),
        }]
    );

    let [pages, page] = pages_objects();
    let malformed = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /AP 4 0 R >> >>".into(),
        pages,
        page,
        "42".into(),
        form("x"),
    ]);
    let mut edit = MutableDocument::new(Document::open(malformed).expect("opens"));
    assert!(matches!(
        edit.set_named_appearance_stream("x", ObjectId::new(5, 0)),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.clear_named_appearance_stream("x"),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        reopened.named_appearance_stream_data(&NamedAppearanceStream {
            name: "bad".into(),
            id: ObjectId::new(1, 0),
        }),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn entries_and_names_are_capped_on_read_and_write() {
    let [pages, page] = pages_objects();
    let pairs: String = (0..4096)
        .map(|index| format!("(n{index:04}) 4 0 R "))
        .collect();
    let at_cap = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Names << /AP << /Names [{pairs}] >> >> >>"),
        pages.clone(),
        page.clone(),
        form("x"),
    ]);
    let document = Document::open(&at_cap[..]).expect("opens");
    assert_eq!(
        document.named_appearance_streams().expect("streams").len(),
        4096
    );
    let mut edit = MutableDocument::new(Document::open(&at_cap[..]).expect("reopens"));
    assert!(matches!(
        edit.set_named_appearance_stream("new", ObjectId::new(4, 0)),
        Err(Error::TooMany {
            what: "named appearance streams",
            limit: 4096
        })
    ));
    edit.set_named_appearance_stream("n0000", ObjectId::new(4, 0))
        .expect("replacing an existing name at the cap succeeds");

    let over_pairs: String = (0..4097)
        .map(|index| format!("(n{index:04}) 4 0 R "))
        .collect();
    let over = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Names << /AP << /Names [{over_pairs}] >> >> >>"),
        pages.clone(),
        page.clone(),
        form("x"),
    ]);
    let document = Document::open(&over[..]).expect("opens");
    assert!(matches!(
        document.named_appearance_streams(),
        Err(Error::TooMany {
            what: "named appearance streams",
            limit: 4096
        })
    ));

    let long = "x".repeat(4097);
    let over_name = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Names << /AP << /Names [({long}) 4 0 R] >> >> >>"),
        pages,
        page,
        form("x"),
    ]);
    let document = Document::open(&over_name[..]).expect("opens");
    assert!(matches!(
        document.named_appearance_streams(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}
