//! Named destination authoring on `MutableDocument` and `DocumentBuilder`,
//! named-destination link annotations and named open actions.

use pdf2::{
    DestinationKind, DestinationView, Document, DocumentBuilder, Error, LinkAction,
    MutableDocument, NamedDestinationEntry, Object, ObjectId, OutlineDestination, Rect,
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
        "<< /Type /Catalog /Pages 2 0 R /Dests << /Old [3 0 R /Fit] >> /Names << /JavaScript 7 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Names [] >>".into(),
        "<< /Names [] >>".into(),
    ])
}

fn entry(name: &str, page: usize, view: DestinationView) -> NamedDestinationEntry {
    NamedDestinationEntry {
        name: name.to_owned(),
        destination: OutlineDestination { page, view },
    }
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("opens")
}

#[test]
fn mutable_named_destinations_round_trip_replace_and_clear() {
    let mut edit = MutableDocument::new(open(&three_pages()));
    edit.set_named_destinations(&[
        entry(
            "beta",
            1,
            DestinationView::Xyz {
                left: Some(10.0),
                top: Some(20.0),
                zoom: Some(1.5),
            },
        ),
        entry("alpha", 0, DestinationView::Fit),
        entry("gamma", 2, DestinationView::FitHorizontally(Some(300.0))),
    ])
    .expect("set destinations");
    edit.set_open_action_destination("beta")
        .expect("overlay authored destination is visible");
    assert!(
        edit.set_open_action_destination("Old").is_err(),
        "a destination replaced by the overlay is no longer visible"
    );
    let reopened = open(&edit.save_incremental().expect("save"));
    assert!(matches!(
        reopened.open_action().expect("open action"),
        Some(LinkAction::GoTo(destination)) if destination.page == Some(1)
    ));
    let named = reopened.named_destinations().expect("named");
    let names: Vec<&str> = named.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["alpha", "beta", "gamma"]);
    assert_eq!(named[0].destination.page, Some(0));
    assert_eq!(named[0].destination.kind, DestinationKind::Fit);
    assert_eq!(named[1].destination.page, Some(1));
    assert_eq!(named[1].destination.kind, DestinationKind::Xyz);
    assert_eq!(named[2].destination.page, Some(2));
    assert_eq!(named[2].destination.kind, DestinationKind::FitHorizontally);
    assert!(
        reopened.named_destination("Old").expect("lookup").is_none(),
        "setting named destinations replaces the legacy /Dests dictionary"
    );
    let catalog = reopened
        .get_object(ObjectId::new(1, 0))
        .expect("catalog")
        .as_dict()
        .cloned()
        .expect("dictionary");
    let Some(Object::Dictionary(names)) = catalog.get(b"Names") else {
        panic!("catalog lacks /Names");
    };
    assert!(
        names.get(b"JavaScript").is_some(),
        "unrelated /Names entries are preserved"
    );

    let mut replacement = MutableDocument::new(open(&edit.save_incremental().expect("save")));
    replacement
        .set_named_destinations(&[entry("delta", 2, DestinationView::Fit)])
        .expect("replace");
    let reopened = open(&replacement.save_incremental().expect("save"));
    assert_eq!(
        reopened.named_destination_names().expect("names"),
        ["delta"]
    );

    let mut cleared = MutableDocument::new(open(&replacement.save_incremental().expect("save")));
    cleared.set_named_destinations(&[]).expect("empty clears");
    let reopened = open(&cleared.save_incremental().expect("save"));
    assert!(reopened.named_destinations().expect("named").is_empty());
    let catalog = reopened
        .get_object(ObjectId::new(1, 0))
        .expect("catalog")
        .as_dict()
        .cloned()
        .expect("dictionary");
    let Some(Object::Dictionary(names)) = catalog.get(b"Names") else {
        panic!("catalog lacks /Names");
    };
    assert!(names.get(b"JavaScript").is_some());
}

#[test]
fn mutable_named_destination_authoring_refuses_bad_entries_atomically() {
    let base = three_pages();
    let mut edit = MutableDocument::new(open(&base));
    assert!(matches!(
        edit.set_named_destinations(&[entry("", 0, DestinationView::Fit)]),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_named_destinations(&[
            entry("same", 0, DestinationView::Fit),
            entry("same", 1, DestinationView::Fit),
        ]),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_named_destinations(&[entry("far", 9, DestinationView::Fit)]),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_named_destinations(&[entry(
            "nan",
            0,
            DestinationView::Xyz {
                left: Some(f64::NAN),
                top: None,
                zoom: None,
            },
        )]),
        Err(Error::Malformed { .. })
    ));
    let too_many: Vec<NamedDestinationEntry> = (0..4097)
        .map(|index| entry(&format!("d{index}"), 0, DestinationView::Fit))
        .collect();
    assert!(matches!(
        edit.set_named_destinations(&too_many),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let reopened = open(&edit.save_incremental().expect("save"));
    assert!(
        reopened.named_destinations().expect("named").is_empty()
            || reopened.named_destination("Old").expect("old").is_some(),
        "a refused call leaves the overlay unchanged"
    );
    let names: Vec<String> = reopened
        .named_destinations()
        .expect("named")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["Old"]);
}

#[test]
fn named_destination_link_annotation_round_trips_and_resolves() {
    let mut edit = MutableDocument::new(open(&three_pages()));
    edit.set_named_destinations(&[entry(
        "chapter",
        1,
        DestinationView::Xyz {
            left: Some(10.0),
            top: Some(20.0),
            zoom: Some(2.0),
        },
    )])
    .expect("set destinations");
    edit.add_named_destination_link_annotation(0, Rect::new(10.0, 10.0, 80.0, 40.0), "chapter")
        .expect("add named link");
    edit.add_named_destination_link_annotation(0, Rect::new(10.0, 60.0, 80.0, 90.0), "later")
        .expect("link before destination is allowed");
    edit.set_named_destinations(&[
        entry(
            "chapter",
            1,
            DestinationView::Xyz {
                left: Some(10.0),
                top: Some(20.0),
                zoom: Some(2.0),
            },
        ),
        entry("later", 2, DestinationView::Fit),
    ])
    .expect("replace destinations");
    let reopened = open(&edit.save_incremental().expect("save"));
    let links = reopened.links().expect("links");
    assert_eq!(links.len(), 2);
    let LinkAction::GoTo(first) = &links[0].1.action else {
        panic!("named link should resolve to a GoTo action");
    };
    assert_eq!(first.page, Some(1));
    assert_eq!(first.kind, DestinationKind::Xyz);
    let LinkAction::GoTo(second) = &links[1].1.action else {
        panic!("named link should resolve to a GoTo action");
    };
    assert_eq!(second.page, Some(2));
    assert_eq!(second.kind, DestinationKind::Fit);

    let mut refused = MutableDocument::new(open(&three_pages()));
    assert!(matches!(
        refused.add_named_destination_link_annotation(0, Rect::new(10.0, 10.0, 80.0, 40.0), ""),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        refused.add_named_destination_link_annotation(
            0,
            Rect::new(10.0, 10.0, 80.0, 40.0),
            &"x".repeat(4097),
        ),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(matches!(
        refused.add_named_destination_link_annotation(
            0,
            Rect::new(10.0, f64::NAN, 80.0, 40.0),
            "chapter",
        ),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        refused.add_named_destination_link_annotation(
            9,
            Rect::new(10.0, 10.0, 80.0, 40.0),
            "chapter",
        ),
        Err(Error::Malformed { .. })
    ));
    let reopened = open(&refused.save_incremental().expect("save"));
    assert!(reopened.links().expect("links").is_empty());
}

#[test]
fn builder_named_destinations_and_open_action_round_trip_and_refuse() {
    let mut builder = DocumentBuilder::new();
    for label in ["One", "Two", "Three"] {
        builder.add_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            format!("BT /F1 12 Tf 10 180 Td ({label}) Tj ET"),
        );
    }
    builder
        .set_named_destinations(&[
            entry("chapter", 1, DestinationView::FitHorizontally(Some(300.0))),
            entry("cover", 0, DestinationView::Fit),
        ])
        .expect("set builder destinations");
    builder
        .set_open_action_destination("chapter")
        .expect("set open action destination");
    let reopened = open(&builder.save().expect("save"));
    assert_eq!(
        reopened.named_destination_names().expect("names"),
        ["chapter", "cover"]
    );
    let chapter = reopened
        .named_destination("chapter")
        .expect("lookup")
        .expect("present");
    assert_eq!(chapter.destination.page, Some(1));
    assert_eq!(chapter.destination.kind, DestinationKind::FitHorizontally);
    let LinkAction::GoTo(action) = reopened.open_action().expect("open").expect("set") else {
        panic!("named open action should resolve to /GoTo");
    };
    assert_eq!(action.page, Some(1));
    assert_eq!(action.kind, DestinationKind::FitHorizontally);

    assert!(matches!(
        builder.set_open_action_destination("missing"),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        builder.set_named_destinations(&[
            entry("dup", 0, DestinationView::Fit),
            entry("dup", 1, DestinationView::Fit),
        ]),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        builder.set_named_destinations(&[entry("far", 9, DestinationView::Fit)]),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        builder.set_named_destinations(&[entry(
            "nan",
            0,
            DestinationView::FitRectangle([0.0, f64::NAN, 1.0, 1.0]),
        )]),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        builder.set_named_destinations(&[entry("", 0, DestinationView::Fit)]),
        Err(Error::Malformed { .. })
    ));
    let reopened = open(&builder.save().expect("save"));
    assert_eq!(
        reopened.named_destination_names().expect("names"),
        ["chapter", "cover"],
        "refused calls leave earlier named destinations unchanged"
    );
    let LinkAction::GoTo(action) = reopened.open_action().expect("open").expect("set") else {
        panic!("open action stays set");
    };
    assert_eq!(action.page, Some(1));

    builder.clear_named_destinations().expect("clear");
    let reopened = open(&builder.save().expect("save"));
    assert!(reopened.named_destinations().expect("named").is_empty());

    let mut replacement = DocumentBuilder::new();
    replacement.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), Vec::new());
    replacement
        .set_named_destinations(&[
            entry("first", 0, DestinationView::Fit),
            entry("second", 0, DestinationView::Fit),
        ])
        .expect("set destinations");
    replacement
        .set_named_destinations(&[entry("only", 0, DestinationView::Fit)])
        .expect("replace destinations");
    let reopened = open(&replacement.save().expect("save"));
    assert_eq!(reopened.named_destination_names().expect("names"), ["only"]);
}

#[test]
fn builder_named_destinations_round_trip_when_encrypted() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), Vec::new());
    builder
        .set_named_destinations(&[entry("start", 0, DestinationView::Fit)])
        .expect("set destinations");
    builder
        .set_open_action_destination("start")
        .expect("set open action");
    builder.encrypt(b"user", b"owner", -4);
    let bytes = builder.save().expect("save encrypted");
    let reopened = Document::open_with_password(bytes, b"user").expect("open encrypted");
    assert_eq!(
        reopened.named_destination_names().expect("names"),
        ["start"]
    );
    assert!(matches!(
        reopened.open_action().expect("open"),
        Some(LinkAction::GoTo(_))
    ));
}
