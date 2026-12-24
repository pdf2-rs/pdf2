//! Library tests for wave 24 authoring: structured `/A` actions on links,
//! form fields and outline items, form action dictionaries and `/SetOCGState`.

#[path = "authoring_wave24_support/mod.rs"]
mod support;
use pdf2::{
    Action, ActionDetail, ActionOutlineEntry, Destination, DestinationKind, Document,
    MutableDocument, ObjectId, OcgStateChange, Rect, RemoteDestination,
};
use support::{build_pdf, make_outline, plain, two_pages, with_form, with_ocgs};

#[test]
fn form_actions_round_trip_and_refuse_reserved_flags() {
    let fixture = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A << /S /SubmitForm /F (https://example.com/submit) /Fields [6 0 R (Other)] /Flags 5 >> >>".into(),
        "<< /Fields [6 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 120 40] /P 3 0 R >>".into(),
    ]);
    let document = Document::open(&fixture[..]).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.link_actions_detail_on(&page).expect("links");
    assert_eq!(
        links[0].action,
        ActionDetail::SubmitForm {
            file: "https://example.com/submit".to_owned(),
            fields: vec!["Name".to_owned(), "Other".to_owned()],
            flags: 5,
        }
    );
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("reopen"));
    let rect = Rect::new(10.0, 20.0, 100.0, 50.0);
    edit.add_link_annotation_with_action(
        0,
        rect,
        &ActionDetail::ResetForm {
            fields: vec!["Name".to_owned()],
            flags: 1,
        },
    )
    .expect("reset form link");
    edit.set_field_action(
        "Name",
        &ActionDetail::ImportData {
            file: "data.fdf".to_owned(),
        },
    )
    .expect("import data action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_detail_on(&page).expect("links");
    assert_eq!(links.len(), 2);
    assert_eq!(
        links[1].action,
        ActionDetail::ResetForm {
            fields: vec!["Name".to_owned()],
            flags: 1,
        }
    );
    assert_eq!(
        reopened.form_field_action("Name").expect("field action"),
        Some(ActionDetail::ImportData {
            file: "data.fdf".to_owned(),
        })
    );

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    let reserved = ActionDetail::SubmitForm {
        file: "https://example.com".to_owned(),
        fields: Vec::new(),
        flags: 1 << 12,
    };
    assert!(edit.set_field_action("Name", &reserved).is_err());
    assert!(
        edit.add_link_annotation_with_action(0, rect, &reserved)
            .is_err()
    );
    assert!(
        edit.add_link_annotation_with_action(
            0,
            rect,
            &ActionDetail::SubmitForm {
                file: String::new(),
                fields: Vec::new(),
                flags: 0,
            },
        )
        .is_err()
    );
    assert!(
        edit.add_link_annotation_with_action(
            0,
            rect,
            &ActionDetail::ResetForm {
                fields: Vec::new(),
                flags: 2,
            },
        )
        .is_err()
    );
    let saved = edit.save_incremental().expect("save after refusals");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    assert_eq!(
        reopened.link_actions_detail_on(&page).expect("links").len(),
        2
    );
    assert_eq!(
        reopened.form_field_action("Name").expect("field action"),
        Some(ActionDetail::ImportData {
            file: "data.fdf".to_owned(),
        })
    );
}

#[test]
fn field_action_round_trips_and_refuses_invalid_actions() {
    let document = Document::open(with_form()).expect("opens");
    assert_eq!(document.form_field_action("Name").expect("none"), None);
    let mut edit = MutableDocument::new(Document::open(with_form()).expect("reopen"));
    let action = ActionDetail::SubmitForm {
        file: "https://example.com/form".to_owned(),
        fields: vec!["Name".to_owned()],
        flags: 3,
    };
    edit.set_field_action("Name", &action).expect("set action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.form_field_action("Name").expect("read"),
        Some(action.clone())
    );
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    assert!(edit.set_field_action("Missing", &action).is_err());
    assert!(
        edit.set_field_action("Name", &ActionDetail::Action(Action::Other("other")))
            .is_err()
    );
    assert!(edit.clear_field_action("Missing").is_err());
    assert!(
        edit.set_field_action(
            "Name",
            &ActionDetail::Action(Action::GoTo(Destination {
                page: Some(9),
                page_ref: None,
                kind: DestinationKind::Fit,
            })),
        )
        .is_err()
    );
    let saved = edit.save_incremental().expect("save after refusals");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.form_field_action("Name").expect("unchanged"),
        Some(action)
    );
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.clear_field_action("Name").expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.form_field_action("Name").expect("cleared"), None);
}

#[test]
fn link_actions_add_set_and_clear_round_trip() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    let rect = Rect::new(10.0, 10.0, 80.0, 30.0);
    let remote = ActionDetail::Action(Action::GoToR {
        file: "remote.pdf".to_owned(),
        destination: RemoteDestination {
            page: Some(2),
            kind: DestinationKind::Fit,
            name: None,
        },
        new_window: true,
    });
    let id = edit
        .add_link_annotation_with_action(0, rect, &remote)
        .expect("add link");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_detail_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].id, Some(id));
    assert_eq!(links[0].action, remote);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_link_action(
        0,
        0,
        &ActionDetail::Action(Action::Uri("https://example.com/updated".to_owned())),
    )
    .expect("set link action");
    let saved = edit.save_incremental().expect("save set");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_detail_on(&page).expect("links");
    assert_eq!(
        links[0].action,
        ActionDetail::Action(Action::Uri("https://example.com/updated".to_owned()))
    );

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.add_square_annotation(
        0,
        Rect::new(100.0, 100.0, 140.0, 140.0),
        [1.0, 0.0, 0.0],
        None,
        1.0,
    )
    .expect("square");
    assert!(edit.set_link_action(0, 1, &remote).is_err());
    assert!(edit.clear_link_action(0, 1).is_err());
    assert!(
        edit.add_link_annotation_with_action(0, Rect::new(f64::NAN, 0.0, 10.0, 10.0), &remote,)
            .is_err()
    );
    assert!(
        edit.add_link_annotation_with_action(
            0,
            rect,
            &ActionDetail::Action(Action::Other("other")),
        )
        .is_err()
    );
    edit.clear_link_action(0, 0).expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_detail_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].action, ActionDetail::Action(Action::Other("none")));
}

#[test]
fn outline_actions_round_trip_and_refuse_both_forms() {
    let mut edit = MutableDocument::new(Document::open(two_pages()).expect("opens"));
    let entries = vec![ActionOutlineEntry {
        title: "Web".to_owned(),
        destination: None,
        action: Some(ActionDetail::Action(Action::Uri(
            "https://example.com".to_owned(),
        ))),
        open: true,
        bold: false,
        italic: false,
        children: vec![ActionOutlineEntry {
            title: "Remote".to_owned(),
            destination: None,
            action: Some(ActionDetail::Action(Action::GoToR {
                file: "other.pdf".to_owned(),
                destination: RemoteDestination {
                    page: Some(1),
                    kind: DestinationKind::Xyz,
                    name: None,
                },
                new_window: false,
            })),
            open: false,
            bold: false,
            italic: false,
            children: Vec::new(),
        }],
    }];
    edit.set_outlines_with_actions(&entries)
        .expect("set outlines");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let items = reopened.outlines().expect("outlines");
    let actions = reopened.outline_actions().expect("actions");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].destination, None);
    assert_eq!(actions.len(), 1);
    assert_eq!(
        actions[0].action,
        Some(ActionDetail::Action(Action::Uri(
            "https://example.com".to_owned(),
        )))
    );
    assert_eq!(actions[0].children[0].action, entries[0].children[0].action);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    let both = vec![ActionOutlineEntry {
        title: "Both".to_owned(),
        destination: Some(pdf2::OutlineDestination {
            page: 0,
            view: pdf2::DestinationView::Fit,
        }),
        action: Some(ActionDetail::Action(Action::Named("NextPage".to_owned()))),
        open: false,
        bold: false,
        italic: false,
        children: Vec::new(),
    }];
    assert!(edit.set_outlines_with_actions(&both).is_err());
    assert!(
        edit.set_outlines_with_actions(&[make_outline(
            "Other",
            Some(ActionDetail::Action(Action::Other("other"))),
        )])
        .is_err()
    );
    let saved = edit.save_incremental().expect("save after refusals");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.outline_actions().expect("actions")[0].action,
        Some(ActionDetail::Action(Action::Uri(
            "https://example.com".to_owned(),
        )))
    );

    let mut builder = Document::new();
    for _ in 0..2 {
        builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    }
    builder
        .set_outlines_with_actions(&[ActionOutlineEntry {
            title: "Jump".to_owned(),
            destination: None,
            action: Some(ActionDetail::Action(Action::GoTo(Destination {
                page: Some(1),
                page_ref: None,
                kind: DestinationKind::Fit,
            }))),
            open: false,
            bold: false,
            italic: false,
            children: Vec::new(),
        }])
        .expect("builder outlines");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let items = reopened.outlines().expect("outlines");
    let actions = reopened.outline_actions().expect("actions");
    assert_eq!(items[0].destination.as_ref().expect("dest").page, Some(1));
    match &actions[0].action {
        Some(ActionDetail::Action(Action::GoTo(destination))) => {
            assert_eq!(destination.page, Some(1));
            assert_eq!(destination.kind, DestinationKind::Fit);
        }
        other => panic!("expected a GoTo action, got {other:?}"),
    }
}

#[test]
fn set_ocg_state_action_round_trips_and_validates_groups() {
    let document = Document::open(with_ocgs()).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.link_actions_detail_on(&page).expect("links");
    assert_eq!(
        links[0].action,
        ActionDetail::SetOcgState {
            changes: vec![
                OcgStateChange::Off(ObjectId::new(5, 0)),
                OcgStateChange::Off(ObjectId::new(6, 0)),
                OcgStateChange::On(ObjectId::new(5, 0)),
            ],
            preserve_radio_buttons: false,
        }
    );
    let mut edit = MutableDocument::new(Document::open(with_ocgs()).expect("reopen"));
    let action = ActionDetail::SetOcgState {
        changes: vec![
            OcgStateChange::On(ObjectId::new(5, 0)),
            OcgStateChange::Toggle(ObjectId::new(6, 0)),
            OcgStateChange::Off(ObjectId::new(5, 0)),
        ],
        preserve_radio_buttons: true,
    };
    edit.add_link_annotation_with_action(0, Rect::new(20.0, 20.0, 60.0, 40.0), &action)
        .expect("add ocg action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_detail_on(&page).expect("links");
    assert_eq!(links.len(), 2);
    assert_eq!(links[1].action, action);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    let undeclared = ActionDetail::SetOcgState {
        changes: vec![OcgStateChange::On(ObjectId::new(9, 0))],
        preserve_radio_buttons: true,
    };
    assert!(
        edit.add_link_annotation_with_action(0, Rect::new(70.0, 20.0, 90.0, 40.0), &undeclared)
            .is_err()
    );
    assert!(edit.set_link_action(0, 0, &undeclared).is_err());
    assert!(
        edit.set_link_action(
            0,
            0,
            &ActionDetail::SetOcgState {
                changes: Vec::new(),
                preserve_radio_buttons: true,
            },
        )
        .is_err()
    );
    let saved = edit.save_incremental().expect("save after refusals");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_detail_on(&page).expect("links");
    assert_eq!(links.len(), 2);
    assert_eq!(
        links[0].action,
        ActionDetail::SetOcgState {
            changes: vec![
                OcgStateChange::Off(ObjectId::new(5, 0)),
                OcgStateChange::Off(ObjectId::new(6, 0)),
                OcgStateChange::On(ObjectId::new(5, 0)),
            ],
            preserve_radio_buttons: false,
        }
    );

    let mut edit = MutableDocument::new(Document::open(with_ocgs()).expect("reopen"));
    let added_id = edit
        .add_optional_content_group(&pdf2::OptionalContentGroupSpec {
            name: "Added".to_owned(),
            intent: Vec::new(),
            visible_by_default: true,
        })
        .expect("new group");
    // A group authored in the same overlay is usable by a state action.
    let overlay_action = ActionDetail::SetOcgState {
        changes: vec![OcgStateChange::On(added_id)],
        preserve_radio_buttons: true,
    };
    edit.add_link_annotation_with_action(0, Rect::new(100.0, 20.0, 120.0, 40.0), &overlay_action)
        .expect("overlay group action");
    let saved = edit.save_incremental().expect("save overlay");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    assert_eq!(
        reopened.link_actions_detail_on(&page).expect("links")[1].action,
        overlay_action
    );
}
