//! Named renditions in the catalog `/Names /Renditions` name tree.

use pdf2::{Document, Error, MutableDocument, NamedRendition, ObjectId};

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

fn pages_objects() -> [String; 2] {
    [
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]
}

fn media(name: &str) -> String {
    format!("<< /Type /Rendition /S /MR /N ({name}) >>")
}

fn selector() -> String {
    "<< /Type /Rendition /S /SR >>".into()
}

fn stream_rendition() -> String {
    "<< /Type /Rendition /S /MR /N (streamed) /Length 4 >>\nstream\nclip\nendstream".into()
}

#[test]
fn reads_sorted_named_renditions_across_indirect_kids() {
    let [pages, page] = pages_objects();
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".into(),
        pages,
        page,
        "<< /Renditions 5 0 R >>".into(),
        "<< /Kids [6 0 R 8 0 R] >>".into(),
        "<< /Names 7 0 R >>".into(),
        "[(a) 10 0 R (b) 11 0 R]".into(),
        "<< /Names [9 0 R 12 0 R (d) 13 0 R] >>".into(),
        "(c)".into(),
        media("a"),
        selector(),
        media("c"),
        stream_rendition(),
    ]);
    let document = Document::open(bytes).expect("opens");
    let renditions = document.named_renditions().expect("renditions");
    let names: Vec<&str> = renditions.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "d"]);
    let ids: Vec<ObjectId> = renditions.iter().map(|entry| entry.id).collect();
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
            .named_rendition("c")
            .expect("lookup")
            .expect("present")
            .id,
        ObjectId::new(12, 0)
    );
    assert!(
        document
            .named_rendition("missing")
            .expect("lookup")
            .is_none()
    );
}

#[test]
fn absent_named_rendition_tree_reads_empty() {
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
            "<< /Type /Catalog /Pages 2 0 R /Names << /Renditions null >> >>".into(),
            pages,
            page,
        ],
    ];
    for objects in cases {
        let document = Document::open(pdf(&objects)).expect("opens");
        assert!(document.named_renditions().expect("renditions").is_empty());
        assert!(
            document
                .named_rendition("missing")
                .expect("lookup")
                .is_none()
        );
    }
}

fn read_tree(entries: &[&str]) -> Result<Vec<NamedRendition>, Error> {
    let [pages, page] = pages_objects();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Names << /Renditions 4 0 R >> >>".to_owned(),
        pages,
        page,
    ];
    objects.extend(entries.iter().map(|body| (*body).to_owned()));
    let document = Document::open(pdf(&objects)).expect("opens");
    document.named_renditions()
}

fn assert_malformed(entries: &[&str]) {
    assert!(
        matches!(read_tree(entries), Err(Error::Malformed { .. })),
        "expected malformed for {entries:?}"
    );
}

#[test]
fn malformed_named_rendition_tree_is_refused() {
    assert_malformed(&["42"]);
    assert_malformed(&["<< /Names 5 0 R >>", "42"]);
    let m = media("x");
    assert_malformed(&["<< /Names [(a) 5 0 R (b)] >>", m.as_str()]);
    assert_malformed(&["<< /Names [/a 5 0 R] >>", m.as_str()]);
    assert_malformed(&["<< /Names [(a) << /S /MR >>] >>"]);
    assert_malformed(&["<< /Names [(a) 5 0 R] >>", "<< /X 1 >>"]);
    assert_malformed(&["<< /Names [(a) 5 0 R] >>", "<< /S /Other >>"]);
    assert_malformed(&["<< /Names [(a) 5 0 R] >>", "<< /S /Foo /Type /Rendition >>"]);
    assert_malformed(&["<< /Names [(a) 5 0 R] >>", "42"]);
    assert_malformed(&["<< /Kids [5 0 R] >>", "42"]);
    assert_malformed(&["<< /Kids [4 0 R] >>"]);
    let unsorted = ["<< /Names [(b) 5 0 R (a) 5 0 R] >>", m.as_str()];
    assert_malformed(&unsorted);
    let duplicate = ["<< /Names [(a) 5 0 R (a) 5 0 R] >>", m.as_str()];
    assert_malformed(&duplicate);
    let long = "x".repeat(4097);
    let long_node = format!("<< /Names [({long}) 5 0 R] >>");
    assert!(matches!(
        read_tree(&[long_node.as_str(), m.as_str()]),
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
        document.named_renditions(),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn rejects_more_than_4096_named_renditions() {
    let m = media("x");
    let mut pairs = String::new();
    for index in 0..=4096 {
        pairs.push_str(&format!("(k{index:04}) 5 0 R "));
    }
    let node = format!("<< /Names [{pairs}] >>");
    assert!(matches!(
        read_tree(&[node.as_str(), m.as_str()]),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}

fn editable_base() -> Vec<u8> {
    let [pages, page] = pages_objects();
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".into(),
        pages,
        page,
        "<< /Dests << /Names [(Go) [3 0 R /Fit]] >> /EmbeddedFiles << /Names [(a.txt) 7 0 R] >> /JavaScript << /Names [] >> /Renditions << /Names [(Old) 5 0 R] >> /Custom (keep) >>".into(),
        media("old"),
        selector(),
        "<< /Type /Filespec /F (a.txt) >>".into(),
    ])
}

#[test]
fn set_and_clear_round_trip_and_preserve_sibling_names() {
    let mut edit = MutableDocument::new(Document::open(editable_base()).expect("opens"));
    edit.set_named_rendition("Beta", ObjectId::new(6, 0))
        .expect("set Beta");
    edit.set_named_rendition("Alpha", ObjectId::new(5, 0))
        .expect("set Alpha");
    edit.set_named_rendition("Beta", ObjectId::new(6, 0))
        .expect("replace Beta");
    edit.clear_named_rendition("Old").expect("clear Old");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.named_renditions().expect("renditions"),
        vec![
            NamedRendition {
                name: "Alpha".into(),
                id: ObjectId::new(5, 0),
            },
            NamedRendition {
                name: "Beta".into(),
                id: ObjectId::new(6, 0),
            },
        ]
    );
    let catalog = reopened.catalog_dict().expect("catalog");
    let names = catalog
        .get(b"Names")
        .and_then(pdf2::Object::as_dict)
        .expect("names dictionary");
    for key in [
        b"Dests".as_slice(),
        b"EmbeddedFiles",
        b"JavaScript",
        b"Custom",
    ] {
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
    cleared.clear_named_rendition("Alpha").expect("clear Alpha");
    let saved = cleared.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.named_renditions().expect("renditions").len(), 1);
    let mut cleared = MutableDocument::new(reopened);
    cleared.clear_named_rendition("Beta").expect("clear Beta");
    cleared
        .clear_named_rendition("Missing")
        .expect("absent clear is a no-op");
    let saved = cleared.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(reopened.named_renditions().expect("renditions").is_empty());
    let catalog = reopened.catalog_dict().expect("catalog");
    let names = catalog
        .get(b"Names")
        .and_then(pdf2::Object::as_dict)
        .expect("names dictionary");
    assert!(names.get(b"Renditions").is_none());
    assert!(names.get(b"Dests").is_some());

    let [pages, page] = pages_objects();
    let solo = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        pages,
        page,
        selector(),
    ]);
    let mut edit = MutableDocument::new(Document::open(solo).expect("opens"));
    edit.set_named_rendition("solo", ObjectId::new(4, 0))
        .expect("set solo");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.named_renditions().expect("renditions").len(), 1);
    let mut cleared = MutableDocument::new(reopened);
    cleared.clear_named_rendition("solo").expect("clear solo");
    let saved = cleared.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(reopened.named_renditions().expect("renditions").is_empty());
    assert!(
        reopened
            .catalog_dict()
            .expect("catalog")
            .get(b"Names")
            .is_none()
    );
}

#[test]
fn set_named_rendition_validates_name_and_target_before_change() {
    let mut edit = MutableDocument::new(Document::open(editable_base()).expect("opens"));
    assert!(matches!(
        edit.set_named_rendition("", ObjectId::new(5, 0)),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_named_rendition("bad", ObjectId::new(7, 0)),
        Err(Error::Malformed { .. })
    ));
    assert!(
        edit.set_named_rendition("bad", ObjectId::new(99, 0))
            .is_err()
    );
    let saved = edit.save_incremental().expect("saves unchanged");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let names: Vec<String> = reopened
        .named_renditions()
        .expect("renditions")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["Old"]);
}
