use pdf2::{
    Action, CatalogAdditionalActions, Collection, CollectionField, CollectionSort, Destination,
    DestinationKind, Document, DocumentBuilder, MutableDocument, PageAdditionalActions, Rect,
    RemoteDestination,
};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn two_page_base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ])
}

fn catalog_actions() -> CatalogAdditionalActions {
    CatalogAdditionalActions {
        will_close: Some(Action::Uri("https://example.com/close".into())),
        will_save: Some(Action::Named("Save".into())),
        did_save: Some(Action::Hide {
            fields: vec!["A".into(), "B".into()],
            hidden: false,
        }),
        will_print: Some(Action::GoTo(Destination {
            page: Some(0),
            page_ref: None,
            kind: DestinationKind::Fit,
        })),
        did_print: Some(Action::GoToR {
            file: "other.pdf".into(),
            destination: RemoteDestination {
                page: Some(1),
                kind: DestinationKind::FitHorizontally,
                name: None,
            },
            new_window: true,
        }),
    }
}

fn page_actions() -> PageAdditionalActions {
    PageAdditionalActions {
        open: Some(Action::Launch {
            file: "viewer.exe".into(),
        }),
        close: Some(Action::Thread {
            file: Some("doc.pdf".into()),
            thread: Some("article".into()),
        }),
    }
}

fn assert_actions(doc: &Document) {
    let read = doc
        .catalog_additional_actions()
        .expect("reads")
        .expect("present");
    assert_eq!(
        read.will_close,
        Some(Action::Uri("https://example.com/close".into()))
    );
    assert_eq!(read.will_save, Some(Action::Named("Save".into())));
    assert_eq!(
        read.did_save,
        Some(Action::Hide {
            fields: vec!["A".into(), "B".into()],
            hidden: false,
        })
    );
    match read.will_print {
        Some(Action::GoTo(destination)) => {
            assert_eq!(destination.page, Some(0));
            assert_eq!(destination.kind, DestinationKind::Fit);
        }
        other => panic!("unexpected /WP action: {other:?}"),
    }
    assert_eq!(
        read.did_print,
        Some(Action::GoToR {
            file: "other.pdf".into(),
            destination: RemoteDestination {
                page: Some(1),
                kind: DestinationKind::FitHorizontally,
                name: None,
            },
            new_window: true,
        })
    );
    let page = doc
        .page_additional_actions(0)
        .expect("reads")
        .expect("present");
    assert_eq!(
        page.open,
        Some(Action::Launch {
            file: "viewer.exe".into(),
        })
    );
    assert_eq!(
        page.close,
        Some(Action::Thread {
            file: Some("doc.pdf".into()),
            thread: Some("article".into()),
        })
    );
    assert_eq!(doc.page_additional_actions(1).expect("reads"), None);
}

#[test]
fn additional_actions_round_trip_clear_and_refuse_atomically() {
    let base = two_page_base();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_catalog_additional_actions(&catalog_actions())
        .expect("writes catalog");
    edit.set_page_additional_actions(0, &page_actions())
        .expect("writes page");
    let doc = reopened(edit);
    assert_actions(&doc);

    // Clearing a page removes only that page's /AA.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_catalog_additional_actions(&catalog_actions())
        .expect("writes");
    edit.clear_page_additional_actions(0).expect("clears page");
    let cleared = reopened(edit);
    assert_eq!(cleared.page_additional_actions(0).expect("reads"), None);
    assert!(
        cleared
            .catalog_additional_actions()
            .expect("reads")
            .is_some()
    );

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_catalog_additional_actions(&catalog_actions())
        .expect("writes");
    edit.set_page_additional_actions(0, &page_actions())
        .expect("writes page");
    edit.clear_catalog_additional_actions()
        .expect("clears catalog");
    let cleared = reopened(edit);
    assert_eq!(cleared.catalog_additional_actions().expect("reads"), None);
    assert!(cleared.page_additional_actions(0).expect("reads").is_some());

    // Invalid triggers leave the overlay unchanged.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    let bad = CatalogAdditionalActions {
        will_close: Some(Action::Other("javascript")),
        ..CatalogAdditionalActions::default()
    };
    assert!(edit.set_catalog_additional_actions(&bad).is_err());
    let bad_page = PageAdditionalActions {
        open: Some(Action::Uri("https://example.com".into())),
        close: Some(Action::GoTo(Destination {
            page: Some(9),
            page_ref: None,
            kind: DestinationKind::Fit,
        })),
    };
    assert!(edit.set_page_additional_actions(0, &bad_page).is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before);
    let unchanged = Document::open(before).expect("opens");
    assert_eq!(unchanged.catalog_additional_actions().expect("reads"), None);
    assert_eq!(unchanged.page_additional_actions(0).expect("reads"), None);

    // New documents author the same triggers.
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder
        .set_catalog_additional_actions(&catalog_actions())
        .expect("writes");
    builder
        .set_page_additional_actions(0, &page_actions())
        .expect("writes page");
    let built = Document::open(builder.save().expect("saves")).expect("opens");
    assert_actions(&built);
    let before = builder.save().expect("saves");
    assert!(builder.set_page_additional_actions(0, &bad_page).is_err());
    assert_eq!(builder.save().expect("saves"), before);
    builder.clear_catalog_additional_actions().expect("clears");
    let cleared = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(cleared.catalog_additional_actions().expect("reads"), None);
}

#[test]
fn additional_actions_refuse_malformed_triggers() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AA << /WC (not-a-dictionary) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AA 4 0 R >>",
        "(not-a-dictionary)",
    ]))
    .expect("opens");
    assert!(doc.catalog_additional_actions().is_err());
    assert!(doc.page_additional_actions(0).is_err());
}

fn sample_collection() -> Collection {
    Collection {
        view: Some("D".into()),
        sort: Some(CollectionSort {
            key: "Title".into(),
            ascending: true,
        }),
        fields: vec![
            CollectionField {
                name: "Title".into(),
                subtype: "S".into(),
                order: Some(0),
                read_only: false,
                hidden: false,
                editable: false,
            },
            CollectionField {
                name: "Created".into(),
                subtype: "D".into(),
                order: Some(1),
                read_only: true,
                hidden: false,
                editable: false,
            },
            CollectionField {
                name: "Pages".into(),
                subtype: "N".into(),
                order: None,
                read_only: false,
                hidden: true,
                editable: false,
            },
        ],
    }
}

#[test]
fn collection_round_trips_clears_and_refuses_atomically() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]);
    let collection = sample_collection();
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.set_collection(&collection).expect("writes");
    let doc = reopened(edit);
    assert_eq!(doc.collection().expect("reads"), Some(collection.clone()));

    let mut edit = MutableDocument::new(doc);
    let before = edit.save_incremental().expect("saves");
    let bad_view = Collection {
        view: Some("Q".into()),
        ..Collection::default()
    };
    assert!(edit.set_collection(&bad_view).is_err());
    let bad_subtype = Collection {
        fields: vec![CollectionField {
            name: "A".into(),
            subtype: "X".into(),
            order: None,
            read_only: false,
            hidden: false,
            editable: false,
        }],
        ..Collection::default()
    };
    assert!(edit.set_collection(&bad_subtype).is_err());
    let duplicate = Collection {
        fields: vec![
            CollectionField {
                name: "A".into(),
                subtype: "S".into(),
                order: None,
                read_only: false,
                hidden: false,
                editable: false,
            },
            CollectionField {
                name: "A".into(),
                subtype: "S".into(),
                order: None,
                read_only: false,
                hidden: false,
                editable: false,
            },
        ],
        ..Collection::default()
    };
    assert!(edit.set_collection(&duplicate).is_err());
    let empty_key = Collection {
        sort: Some(CollectionSort {
            key: String::new(),
            ascending: true,
        }),
        ..Collection::default()
    };
    assert!(edit.set_collection(&empty_key).is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before);
    let still = Document::open(before).expect("opens");
    assert_eq!(still.collection().expect("reads"), Some(collection.clone()));

    let mut edit = MutableDocument::new(still);
    edit.clear_collection().expect("clears");
    let cleared = reopened(edit);
    assert_eq!(cleared.collection().expect("reads"), None);

    // New documents author and clear the collection.
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder.set_collection(&collection).expect("writes");
    let built = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(built.collection().expect("reads"), Some(collection.clone()));
    let before = builder.save().expect("saves");
    assert!(builder.set_collection(&bad_view).is_err());
    assert_eq!(builder.save().expect("saves"), before);
    builder.clear_collection().expect("clears");
    let cleared = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(cleared.collection().expect("reads"), None);
}
