use pdf2::{
    Destination, DestinationKind, Document, Error, LinkAction, MutableDocument, Object, ObjectId,
    ViewerPreferences,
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

#[test]
fn viewer_preferences_authoring_round_trips_and_clears() {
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
    let mut edit = MutableDocument::new(open(&three_pages()));
    edit.set_viewer_preferences(&preferences)
        .expect("set preferences");
    let overlay = catalog(&edit);
    let Some(Object::Dictionary(prefs)) = overlay.get(b"ViewerPreferences") else {
        panic!("overlay lacks /ViewerPreferences");
    };
    assert_eq!(prefs.get(b"HideToolbar"), Some(&Object::Boolean(true)));
    assert_eq!(prefs.get(b"Direction"), Some(&Object::name("R2L")));
    assert_eq!(prefs.get(b"PrintScaling"), Some(&Object::name("None")));
    assert_eq!(
        prefs.get(b"NonFullScreenPageMode"),
        Some(&Object::name("UseOutlines"))
    );
    assert_eq!(
        prefs.get(b"Duplex"),
        Some(&Object::name("DuplexFlipShortEdge"))
    );
    let saved = edit.save_incremental().expect("save");
    assert_eq!(
        open(&saved).viewer_preferences().expect("preferences"),
        Some(preferences.clone())
    );

    let mut cleared = MutableDocument::new(open(&saved));
    cleared
        .set_viewer_preferences(&ViewerPreferences::default())
        .expect("clear fields");
    let reopened = open(&cleared.save_incremental().expect("save"));
    assert_eq!(reopened.viewer_preferences().expect("preferences"), None);

    let mut edit = MutableDocument::new(open(&three_pages()));
    edit.set_viewer_preferences(&preferences)
        .expect("set preferences");
    let saved = edit.save_incremental().expect("save");
    let mut direct = MutableDocument::new(open(&saved));
    direct.clear_viewer_preferences().expect("clear");
    assert!(!catalog(&direct).contains_key(b"ViewerPreferences"));
    let reopened = open(&direct.save_incremental().expect("save"));
    assert_eq!(reopened.viewer_preferences().expect("preferences"), None);

    let mut edit = MutableDocument::new(open(&three_pages()));
    let long_name = ViewerPreferences {
        duplex: Some("x".repeat(4097)),
        ..ViewerPreferences::default()
    };
    assert!(matches!(
        edit.set_viewer_preferences(&long_name),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let empty_name = ViewerPreferences {
        non_full_screen_page_mode: Some(String::new()),
        ..ViewerPreferences::default()
    };
    assert!(edit.set_viewer_preferences(&empty_name).is_err());
    assert!(edit.changes().is_empty());
}

fn goto(page: usize, kind: DestinationKind) -> LinkAction {
    LinkAction::GoTo(Destination {
        page: Some(page),
        page_ref: None,
        kind,
    })
}

#[test]
fn open_action_authoring_round_trips_and_clears() {
    let mut edit = MutableDocument::new(open(&three_pages()));
    edit.set_open_action_page(1).expect("page open action");
    assert_eq!(
        catalog(&edit).get(b"OpenAction"),
        Some(&Object::Array(vec![
            Object::Reference(ObjectId::new(4, 0)),
            Object::name("Fit"),
        ]))
    );
    let saved = edit.save_incremental().expect("save");
    assert_eq!(
        open(&saved).open_action().expect("open action"),
        Some(LinkAction::GoTo(Destination {
            page: Some(1),
            page_ref: Some(ObjectId::new(4, 0)),
            kind: DestinationKind::Fit,
        }))
    );

    let mut cleared = MutableDocument::new(open(&saved));
    cleared.clear_open_action().expect("clear");
    assert!(!catalog(&cleared).contains_key(b"OpenAction"));
    let reopened = open(&cleared.save_incremental().expect("save"));
    assert_eq!(reopened.open_action().expect("open action"), None);

    let mut uri = MutableDocument::new(open(&three_pages()));
    uri.set_open_action_uri("https://example.org/start")
        .expect("uri open action");
    let saved = uri.save_incremental().expect("save");
    assert_eq!(
        open(&saved).open_action().expect("open action"),
        Some(LinkAction::Uri("https://example.org/start".to_owned()))
    );

    for kind in [
        DestinationKind::Fit,
        DestinationKind::FitHorizontally,
        DestinationKind::FitVertically,
        DestinationKind::FitRectangle,
        DestinationKind::Xyz,
    ] {
        let mut edit = MutableDocument::new(open(&three_pages()));
        edit.set_open_action(&goto(2, kind))
            .expect("goto open action");
        let saved = edit.save_incremental().expect("save");
        match open(&saved).open_action().expect("open action") {
            Some(LinkAction::GoTo(destination)) => {
                assert_eq!(destination.page, Some(2));
                assert_eq!(destination.page_ref, Some(ObjectId::new(5, 0)));
                assert_eq!(destination.kind, kind);
            }
            other => panic!("expected GoTo {kind:?}, got {other:?}"),
        }
    }

    let mut uri = MutableDocument::new(open(&three_pages()));
    uri.set_open_action(&LinkAction::Uri("https://example.org/".to_owned()))
        .expect("generic uri");
    let reopened = open(&uri.save_incremental().expect("save"));
    assert_eq!(
        reopened.open_action().expect("open action"),
        Some(LinkAction::Uri("https://example.org/".to_owned()))
    );

    let mut edit = MutableDocument::new(open(&three_pages()));
    assert!(matches!(
        edit.set_open_action(&LinkAction::Other("Launch")),
        Err(Error::Unsupported { .. })
    ));
    assert!(
        edit.set_open_action(&LinkAction::GoTo(Destination {
            page: None,
            page_ref: None,
            kind: DestinationKind::Fit,
        }))
        .is_err()
    );
    assert!(
        edit.set_open_action(&goto(3, DestinationKind::Fit))
            .is_err()
    );
    assert!(
        edit.set_open_action(&goto(0, DestinationKind::Unknown))
            .is_err()
    );
    assert!(edit.set_open_action_page(3).is_err());
    assert!(edit.changes().is_empty());

    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(start) [3 0 R /Fit]] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
    ]);
    let mut destination = MutableDocument::new(open(&base));
    destination
        .set_open_action_destination("start")
        .expect("named open action");
    let reopened = open(&destination.save_incremental().expect("save"));
    assert!(matches!(
        reopened.open_action().expect("open action"),
        Some(LinkAction::GoTo(destination)) if destination.page == Some(0)
    ));
}
