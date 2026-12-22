use pdf2::{
    Destination, DestinationKind, DestinationView, Document, Error, MutableDocument, Object,
    ObjectId, OutlineDestination, OutlineEntry,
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

fn three_pages() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".to_owned(),
    ])
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("opens")
}

fn catalog(edit: &MutableDocument) -> pdf2::Dictionary {
    edit.get_object(ObjectId::new(1, 0))
        .expect("catalog")
        .as_dict()
        .cloned()
        .expect("dictionary")
}

fn entry(
    title: &str,
    destination: Option<OutlineDestination>,
    open: bool,
    bold: bool,
    italic: bool,
    children: Vec<OutlineEntry>,
) -> OutlineEntry {
    OutlineEntry {
        title: title.to_owned(),
        destination,
        open,
        bold,
        italic,
        children,
    }
}

fn placed(page: usize, view: DestinationView) -> OutlineDestination {
    OutlineDestination { page, view }
}

fn fit(page: usize) -> OutlineDestination {
    placed(page, DestinationView::Fit)
}

fn sample_entries() -> Vec<OutlineEntry> {
    vec![
        entry(
            "Chapter 1",
            Some(fit(0)),
            true,
            true,
            false,
            vec![
                entry(
                    "Section 1.1",
                    Some(placed(
                        1,
                        DestinationView::Xyz {
                            left: Some(10.0),
                            top: Some(150.0),
                            zoom: Some(1.5),
                        },
                    )),
                    false,
                    false,
                    true,
                    vec![entry(
                        "Detail",
                        Some(placed(2, DestinationView::FitHorizontally(Some(90.0)))),
                        false,
                        false,
                        false,
                        Vec::new(),
                    )],
                ),
                entry(
                    "Section 1.2",
                    Some(placed(1, DestinationView::FitVertically(Some(5.0)))),
                    true,
                    false,
                    false,
                    Vec::new(),
                ),
            ],
        ),
        entry("Chapter 2", None, false, true, true, Vec::new()),
        entry(
            "Chapter 3",
            Some(placed(
                2,
                DestinationView::FitRectangle([0.0, 0.0, 100.0, 200.0]),
            )),
            false,
            false,
            false,
            Vec::new(),
        ),
    ]
}

#[test]
fn outlines_round_trip_nested_flags_counts_and_destinations() {
    let bytes = three_pages();
    let mut edit = MutableDocument::new(open(&bytes));
    edit.set_outlines(&sample_entries()).expect("set outlines");

    let root_id = ObjectId::new(6, 0);
    let overlay = catalog(&edit);
    assert_eq!(overlay.get(b"Outlines"), Some(&Object::Reference(root_id)));
    let root = edit
        .get_object(root_id)
        .expect("root")
        .as_dict()
        .cloned()
        .expect("root dictionary");
    assert_eq!(
        root.get(b"Type").and_then(Object::as_name),
        Some(b"Outlines".as_slice())
    );
    assert_eq!(
        root.get(b"First"),
        Some(&Object::Reference(ObjectId::new(7, 0)))
    );
    assert_eq!(
        root.get(b"Last"),
        Some(&Object::Reference(ObjectId::new(9, 0)))
    );
    assert_eq!(root.get(b"Count"), Some(&Object::Integer(6)));

    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&bytes));
    let mut repeat = MutableDocument::new(open(&bytes));
    repeat
        .set_outlines(&sample_entries())
        .expect("set outlines");
    assert_eq!(
        repeat.changes().keys().collect::<Vec<_>>(),
        edit.changes().keys().collect::<Vec<_>>(),
        "object ids are deterministic"
    );

    let reopened = open(&saved);
    let outlines = reopened.outlines().expect("outlines");
    assert_eq!(outlines.len(), 3);
    let chapter = &outlines[0];
    assert_eq!(
        (
            chapter.title.as_str(),
            chapter.open,
            chapter.bold,
            chapter.italic
        ),
        ("Chapter 1", true, true, false)
    );
    assert_eq!(
        chapter.destination,
        Some(Destination {
            page: Some(0),
            page_ref: Some(ObjectId::new(3, 0)),
            kind: DestinationKind::Fit,
        })
    );
    assert_eq!(chapter.children.len(), 2);
    let section = &chapter.children[0];
    assert_eq!(
        (section.title.as_str(), section.open, section.italic),
        ("Section 1.1", false, true)
    );
    assert_eq!(
        section.destination,
        Some(Destination {
            page: Some(1),
            page_ref: Some(ObjectId::new(4, 0)),
            kind: DestinationKind::Xyz,
        })
    );
    let detail = &section.children[0];
    assert_eq!(
        (detail.title.as_str(), &detail.destination),
        (
            "Detail",
            &Some(Destination {
                page: Some(2),
                page_ref: Some(ObjectId::new(5, 0)),
                kind: DestinationKind::FitHorizontally,
            })
        )
    );
    assert_eq!(
        chapter.children[1].destination.as_ref().map(|d| d.kind),
        Some(DestinationKind::FitVertically)
    );
    let second = &outlines[1];
    assert_eq!(
        (
            second.title.as_str(),
            second.open,
            second.bold,
            second.italic
        ),
        ("Chapter 2", false, true, true)
    );
    assert_eq!(second.destination, None);
    assert_eq!(outlines[2].title, "Chapter 3");
    assert_eq!(
        outlines[2].destination.as_ref().map(|d| d.kind),
        Some(DestinationKind::FitRectangle)
    );

    let dict = |number| {
        reopened
            .get_object(ObjectId::new(number, 0))
            .expect("object")
            .as_dict()
            .cloned()
            .expect("dictionary")
    };
    let chapter_one = dict(7);
    assert_eq!(
        chapter_one.get(b"Parent"),
        Some(&Object::Reference(root_id))
    );
    assert_eq!(
        chapter_one.get(b"Next"),
        Some(&Object::Reference(ObjectId::new(8, 0)))
    );
    assert_eq!(
        chapter_one.get(b"First"),
        Some(&Object::Reference(ObjectId::new(10, 0)))
    );
    assert_eq!(
        chapter_one.get(b"Last"),
        Some(&Object::Reference(ObjectId::new(11, 0)))
    );
    assert_eq!(chapter_one.get(b"Count"), Some(&Object::Integer(3)));
    assert_eq!(chapter_one.get(b"F"), Some(&Object::Integer(2)));
    let section_dict = dict(10);
    assert_eq!(section_dict.get(b"Prev"), None);
    assert_eq!(
        section_dict.get(b"Next"),
        Some(&Object::Reference(ObjectId::new(11, 0)))
    );
    assert_eq!(section_dict.get(b"Count"), Some(&Object::Integer(-1)));
    assert_eq!(section_dict.get(b"F"), Some(&Object::Integer(1)));
    let chapter_two = dict(8);
    assert_eq!(
        chapter_two.get(b"Prev"),
        Some(&Object::Reference(ObjectId::new(7, 0)))
    );
    assert_eq!(
        chapter_two.get(b"Next"),
        Some(&Object::Reference(ObjectId::new(9, 0)))
    );
    assert_eq!(chapter_two.get(b"F"), Some(&Object::Integer(3)));
    assert_eq!(
        dict(12).get(b"Dest"),
        Some(&Object::Array(vec![
            Object::Reference(ObjectId::new(5, 0)),
            Object::name("FitH"),
            Object::Real(90.0),
        ]))
    );
}

#[test]
fn empty_outlines_clear_the_catalog_entry() {
    let mut edit = MutableDocument::new(open(&three_pages()));
    edit.set_outlines(&[entry("Only", Some(fit(0)), false, false, false, Vec::new())])
        .expect("set");
    let saved = edit.save_incremental().expect("save");
    let with_outlines = open(&saved);
    assert_eq!(with_outlines.outlines().expect("outlines").len(), 1);

    let mut cleared = MutableDocument::new(open(&saved));
    cleared.set_outlines(&[]).expect("clear");
    assert!(!catalog(&cleared).contains_key(b"Outlines"));
    let reopened = open(&cleared.save_incremental().expect("save"));
    assert!(reopened.outlines().expect("outlines").is_empty());
    assert!(
        !reopened
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"Outlines")
    );

    let mut direct = MutableDocument::new(open(&saved));
    direct.clear_outlines().expect("clear");
    let reopened = open(&direct.save_incremental().expect("save"));
    assert!(reopened.outlines().expect("outlines").is_empty());
}

#[test]
fn outline_authoring_refuses_bad_pages_depth_and_values() {
    let mut edit = MutableDocument::new(open(&three_pages()));
    let bad_page = entry("Bad", Some(fit(3)), false, false, false, Vec::new());
    assert!(edit.set_outlines(&[bad_page]).is_err());
    assert!(
        edit.changes().is_empty(),
        "a refused outline leaves no overlay writes"
    );

    let mut deep = entry("Leaf", Some(fit(0)), false, false, false, Vec::new());
    for _ in 0..65 {
        deep = entry("Level", Some(fit(0)), false, false, false, vec![deep]);
    }
    let mut edit = MutableDocument::new(open(&three_pages()));
    assert!(edit.set_outlines(&[deep]).is_err());
    assert!(edit.changes().is_empty());

    let mut boundary = entry("Leaf", Some(fit(0)), false, false, false, Vec::new());
    for _ in 0..64 {
        boundary = entry("Level", Some(fit(0)), false, false, false, vec![boundary]);
    }
    let mut edit = MutableDocument::new(open(&three_pages()));
    edit.set_outlines(&[boundary])
        .expect("depth 64 is readable");
    let reopened = open(&edit.save_incremental().expect("save"));
    assert_eq!(reopened.document_outline_count().expect("count"), 65);

    let non_finite = entry(
        "NaN",
        Some(placed(
            0,
            DestinationView::Xyz {
                left: Some(f64::NAN),
                top: None,
                zoom: None,
            },
        )),
        false,
        false,
        false,
        Vec::new(),
    );
    let mut edit = MutableDocument::new(open(&three_pages()));
    assert!(edit.set_outlines(&[non_finite]).is_err());
    assert!(edit.changes().is_empty());

    let long_title = entry(&"x".repeat(4097), None, false, false, false, Vec::new());
    let mut edit = MutableDocument::new(open(&three_pages()));
    assert!(matches!(
        edit.set_outlines(&[long_title]),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(edit.changes().is_empty());
}
