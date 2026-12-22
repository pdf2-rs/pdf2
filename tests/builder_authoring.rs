//! New-document authoring through `DocumentBuilder`: `/Info` fields, viewer
//! preferences, page labels and outlines round-trip through `Document::open`.

use pdf2::{
    DestinationKind, DestinationView, Document, DocumentBuilder, DocumentInfo, Error, Object,
    ObjectId, OutlineDestination, OutlineEntry, PageLabelRange, Rect, ViewerPreferences,
};

fn builder_with_three_pages() -> (DocumentBuilder, Vec<ObjectId>) {
    let mut builder = Document::new();
    let mut pages = Vec::new();
    for (index, label) in ["One", "Two", "Three"].into_iter().enumerate() {
        let number = builder.add_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            format!("BT /F1 12 Tf 10 180 Td ({label} {index}) Tj ET"),
        );
        pages.push(ObjectId::new(number, 0));
    }
    (builder, pages)
}

fn entry(title: &str, destination: Option<OutlineDestination>) -> OutlineEntry {
    OutlineEntry {
        title: title.to_owned(),
        destination,
        open: false,
        bold: false,
        italic: false,
        children: Vec::new(),
    }
}

fn fit(page: usize) -> OutlineDestination {
    OutlineDestination {
        page,
        view: DestinationView::Fit,
    }
}

fn label(start: usize, style: Option<&str>, prefix: Option<&str>, first: i64) -> PageLabelRange {
    PageLabelRange {
        start,
        style: style.map(str::to_owned),
        prefix: prefix.map(str::to_owned),
        first,
    }
}

#[test]
fn info_fields_round_trip_and_are_replaced_in_place() {
    let info = DocumentInfo {
        title: Some("Authored title".to_owned()),
        author: Some("A. Author".to_owned()),
        subject: Some("Subject".to_owned()),
        keywords: Some("one two".to_owned()),
        creator: Some("Creator".to_owned()),
        producer: Some("pdf2 builder".to_owned()),
        creation_date: Some("D:20261216120000Z".to_owned()),
        modification_date: Some("D:20261216130000+01'00'".to_owned()),
    };
    let mut builder = DocumentBuilder::new();
    builder.set_info_fields(&info).expect("set info");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(reopened.info_fields().expect("info"), Some(info.clone()));

    let replacement = DocumentInfo {
        title: Some("Replaced".to_owned()),
        ..DocumentInfo::default()
    };
    builder.set_info_fields(&replacement).expect("replace info");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.info_fields().expect("info"),
        Some(replacement.clone())
    );

    let invalid = DocumentInfo {
        modification_date: Some("not a date".to_owned()),
        ..DocumentInfo::default()
    };
    assert!(matches!(
        builder.set_info_fields(&invalid),
        Err(Error::Malformed { .. })
    ));
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(reopened.info_fields().expect("info"), Some(replacement));
}

#[test]
fn a_builder_without_info_fields_still_omits_the_info_dictionary() {
    let (builder, _) = builder_with_three_pages();
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert!(!reopened.trailer().contains_key(b"Info"));
    assert_eq!(reopened.info_fields().expect("info"), None);
}

#[test]
fn viewer_preferences_round_trip_clear_and_refuse_bad_names() {
    let preferences = ViewerPreferences {
        hide_toolbar: true,
        hide_menubar: true,
        hide_window_ui: true,
        fit_window: true,
        center_window: true,
        display_doc_title: true,
        direction_right_to_left: true,
        print_scaling_none: true,
        non_full_screen_page_mode: Some("UseOutlines".to_owned()),
        duplex: Some("DuplexFlipShortEdge".to_owned()),
        pick_tray_by_pdf_size: true,
        ..ViewerPreferences::default()
    };
    let (mut builder, _) = builder_with_three_pages();
    builder
        .set_viewer_preferences(&preferences)
        .expect("set preferences");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.viewer_preferences().expect("preferences"),
        Some(preferences.clone())
    );

    let empty_name = ViewerPreferences {
        duplex: Some(String::new()),
        ..ViewerPreferences::default()
    };
    assert!(builder.set_viewer_preferences(&empty_name).is_err());
    let long_name = ViewerPreferences {
        non_full_screen_page_mode: Some("x".repeat(4097)),
        ..ViewerPreferences::default()
    };
    assert!(matches!(
        builder.set_viewer_preferences(&long_name),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.viewer_preferences().expect("preferences"),
        Some(preferences)
    );

    builder
        .set_viewer_preferences(&ViewerPreferences::default())
        .expect("clear preferences");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(reopened.viewer_preferences().expect("preferences"), None);
}

#[test]
fn page_labels_round_trip_sorted_and_refuse_bad_ranges() {
    let (mut builder, _) = builder_with_three_pages();
    let ranges = [
        label(2, Some("r"), Some("App-"), 4),
        label(0, Some("D"), None, 1),
    ];
    builder.set_page_labels(&ranges).expect("set labels");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.page_labels().expect("labels"),
        vec!["1".to_owned(), "2".to_owned(), "App-iv".to_owned()]
    );

    let out_of_range = [label(3, Some("D"), None, 1)];
    assert!(matches!(
        builder.set_page_labels(&out_of_range),
        Err(Error::Malformed { .. })
    ));
    let duplicate = [label(1, Some("D"), None, 1), label(1, Some("a"), None, 1)];
    assert!(builder.set_page_labels(&duplicate).is_err());
    let unknown_style = [label(0, Some("Q"), None, 1)];
    assert!(builder.set_page_labels(&unknown_style).is_err());
    let bad_first = [label(0, Some("D"), None, 0)];
    assert!(builder.set_page_labels(&bad_first).is_err());
    assert!(builder.set_page_labels(&[]).is_err());
    let long_prefix = [label(0, Some("D"), Some(&"x".repeat(4097)), 1)];
    assert!(matches!(
        builder.set_page_labels(&long_prefix),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.page_labels().expect("labels"),
        vec!["1".to_owned(), "2".to_owned(), "App-iv".to_owned()],
        "a refused change leaves the previous labels"
    );
}

#[test]
fn outlines_round_trip_with_page_indices_resolved_to_generated_pages() {
    let (mut builder, pages) = builder_with_three_pages();
    let entries = vec![OutlineEntry {
        title: "Chapter 1".to_owned(),
        destination: Some(fit(0)),
        open: true,
        bold: true,
        italic: false,
        children: vec![
            OutlineEntry {
                title: "Section 1.1".to_owned(),
                destination: Some(OutlineDestination {
                    page: 1,
                    view: DestinationView::Xyz {
                        left: Some(10.0),
                        top: Some(150.0),
                        zoom: Some(1.5),
                    },
                }),
                open: false,
                bold: false,
                italic: true,
                children: vec![entry(
                    "Detail",
                    Some(OutlineDestination {
                        page: 2,
                        view: DestinationView::FitHorizontally(Some(90.0)),
                    }),
                )],
            },
            entry(
                "Section 1.2",
                Some(OutlineDestination {
                    page: 1,
                    view: DestinationView::FitVertically(Some(5.0)),
                }),
            ),
        ],
    }];
    builder.set_outlines(&entries).expect("set outlines");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let outlines = reopened.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1);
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
    let destination = chapter.destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.page_ref, Some(pages[0]));
    assert_eq!(destination.kind, DestinationKind::Fit);
    assert_eq!(chapter.children.len(), 2);
    let section = &chapter.children[0];
    assert_eq!(section.title, "Section 1.1");
    let destination = section.destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(1));
    assert_eq!(destination.page_ref, Some(pages[1]));
    assert_eq!(destination.kind, DestinationKind::Xyz);
    let detail = &section.children[0];
    assert_eq!(detail.title, "Detail");
    let destination = detail.destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(2));
    assert_eq!(destination.page_ref, Some(pages[2]));
    assert_eq!(destination.kind, DestinationKind::FitHorizontally);
    assert_eq!(
        chapter.children[1].destination.as_ref().map(|d| d.kind),
        Some(DestinationKind::FitVertically)
    );

    let cleared = [entry("Only", Some(fit(1)))];
    builder.set_outlines(&cleared).expect("replace outlines");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let outlines = reopened.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].title, "Only");

    builder.set_outlines(&[]).expect("clear outlines");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert!(reopened.outlines().expect("outlines").is_empty());
    assert!(
        !reopened
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"Outlines")
    );
}

#[test]
fn outline_authoring_refuses_bad_pages_titles_depth_and_values() {
    let (mut builder, _) = builder_with_three_pages();
    let valid = [entry("Keep", Some(fit(0)))];
    builder.set_outlines(&valid).expect("set outlines");

    let bad_page = [entry("Bad", Some(fit(3)))];
    assert!(builder.set_outlines(&bad_page).is_err());
    let empty_title = [entry("", Some(fit(0)))];
    assert!(builder.set_outlines(&empty_title).is_err());
    let long_title = [entry(&"x".repeat(4097), None)];
    assert!(matches!(
        builder.set_outlines(&long_title),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let non_finite = [entry(
        "NaN",
        Some(OutlineDestination {
            page: 0,
            view: DestinationView::Xyz {
                left: Some(f64::NAN),
                top: None,
                zoom: None,
            },
        }),
    )];
    assert!(builder.set_outlines(&non_finite).is_err());
    let mut deep = entry("Leaf", Some(fit(0)));
    for _ in 0..65 {
        deep = OutlineEntry {
            title: "Level".to_owned(),
            destination: Some(fit(0)),
            open: false,
            bold: false,
            italic: false,
            children: vec![deep],
        };
    }
    assert!(builder.set_outlines(&[deep]).is_err());

    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let outlines = reopened.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].title, "Keep");
    let root = reopened
        .catalog_dict()
        .expect("catalog")
        .get(b"Outlines")
        .cloned()
        .expect("/Outlines");
    assert!(matches!(root, Object::Reference(_)));
}

#[test]
fn encrypted_builder_keeps_authored_fields_readable() {
    let (mut builder, _) = builder_with_three_pages();
    let info = DocumentInfo {
        title: Some("Secret title".to_owned()),
        author: Some("Secret author".to_owned()),
        ..DocumentInfo::default()
    };
    builder.set_info_fields(&info).expect("set info");
    builder
        .set_viewer_preferences(&ViewerPreferences {
            display_doc_title: true,
            ..ViewerPreferences::default()
        })
        .expect("set preferences");
    builder
        .set_page_labels(&[label(0, Some("D"), None, 1)])
        .expect("set labels");
    builder
        .set_outlines(&[entry("Start", Some(fit(0)))])
        .expect("set outlines");
    builder.encrypt(b"user", b"owner", -4);
    let bytes = builder.save().expect("save encrypted");
    assert!(!String::from_utf8_lossy(&bytes).contains("Secret title"));
    let reopened = Document::open_with_password(bytes, b"user").expect("reopen encrypted");
    assert_eq!(reopened.info_fields().expect("info"), Some(info));
    assert_eq!(
        reopened.viewer_preferences().expect("preferences"),
        Some(ViewerPreferences {
            display_doc_title: true,
            ..ViewerPreferences::default()
        })
    );
    assert_eq!(
        reopened.page_labels().expect("labels"),
        vec!["1".to_owned(), "2".to_owned(), "3".to_owned()]
    );
    let outlines = reopened.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].title, "Start");
}
