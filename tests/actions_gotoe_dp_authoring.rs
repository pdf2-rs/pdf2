//! `/GoToE` and `/GoToDp` action authoring (§12.6.4.4, §12.6.4.5) across link,
//! field, outline, `/OpenAction` and `/AA` surfaces, with bounded-chain and
//! declared document-part refusal tests.

use pdf2::{
    ActionDetail, ActionOutlineEntry, CatalogAdditionalActionsDetail, DestinationKind, Document,
    Error, FieldAdditionalActionsDetail, GoToERelationship, GoToETarget, GoToETargetAnnotation,
    GoToETargetPage, MutableDocument, ObjectId, PageAdditionalActionsDetail, Rect,
    RemoteDestination,
};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn base_objects() -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R /DPartRoot << /DPartRootNode 6 0 R >> >>"
            .into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>".into(),
        "<< /Fields [5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 100 30] /P 3 0 R >>"
            .into(),
        "<< /Type /DPart /DParts [7 0 R] >>".into(),
        "<< /Type /DPart /Parent 6 0 R >>".into(),
    ]
}

fn base_document() -> Document {
    Document::open(pdf(&base_objects())).expect("opens")
}

fn sample_gotoe() -> ActionDetail {
    ActionDetail::GoToE {
        file: "embedded.pdf".into(),
        destination: RemoteDestination {
            page: Some(2),
            kind: DestinationKind::FitHorizontally,
            name: None,
        },
        new_window: true,
        target: Some(GoToETarget {
            relationship: GoToERelationship::Child,
            name: Some("Embedded document".into()),
            page: None,
            annotation: None,
            target: Some(Box::new(GoToETarget {
                relationship: GoToERelationship::Parent,
                name: None,
                page: None,
                annotation: None,
                target: Some(Box::new(GoToETarget {
                    relationship: GoToERelationship::Child,
                    name: None,
                    page: Some(GoToETargetPage::Page(2)),
                    annotation: Some(GoToETargetAnnotation::Index(4)),
                    target: Some(Box::new(GoToETarget {
                        relationship: GoToERelationship::Child,
                        name: None,
                        page: Some(GoToETargetPage::Named("Chapter 1".into())),
                        annotation: Some(GoToETargetAnnotation::Name("annot-7".into())),
                        target: None,
                    })),
                })),
            })),
        }),
    }
}

fn assert_all_surfaces(action: &ActionDetail) {
    let mut edit = MutableDocument::new(base_document());
    edit.add_link_annotation_with_action(0, Rect::new(10.0, 10.0, 80.0, 30.0), action)
        .expect("link action");
    edit.set_field_action("Name", action).expect("field action");
    edit.set_outlines_with_actions(&[ActionOutlineEntry {
        title: "Go".into(),
        destination: None,
        action: Some(action.clone()),
        open: false,
        bold: false,
        italic: false,
        children: Vec::new(),
    }])
    .expect("outline action");
    edit.set_open_action_detail(action).expect("open action");
    edit.set_catalog_additional_actions_detail(&CatalogAdditionalActionsDetail {
        will_close: Some(action.clone()),
        ..CatalogAdditionalActionsDetail::default()
    })
    .expect("catalog AA");
    edit.set_page_additional_actions_detail(
        0,
        &PageAdditionalActionsDetail {
            open: Some(action.clone()),
            close: None,
        },
    )
    .expect("page AA");
    edit.set_field_additional_actions_detail(
        "Name",
        &FieldAdditionalActionsDetail {
            keystroke: Some(action.clone()),
            ..FieldAdditionalActionsDetail::default()
        },
    )
    .expect("field AA");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_detail_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].action, *action);
    assert_eq!(
        reopened.form_field_action("Name").expect("field"),
        Some(action.clone())
    );
    assert_eq!(
        reopened.outline_actions().expect("outlines")[0].action,
        Some(action.clone())
    );
    assert_eq!(
        reopened.open_action_full_detail().expect("open action"),
        Some(action.clone())
    );
    assert_eq!(
        reopened
            .catalog_additional_actions_detail()
            .expect("catalog AA")
            .expect("present")
            .will_close,
        Some(action.clone())
    );
    assert_eq!(
        reopened
            .page_additional_actions_detail(0)
            .expect("page AA")
            .expect("present")
            .open,
        Some(action.clone())
    );
    assert_eq!(
        reopened
            .field_additional_actions_detail("Name")
            .expect("field AA")
            .expect("present")
            .keystroke,
        Some(action.clone())
    );
}

#[test]
fn goto_e_round_trips_through_every_authoring_surface() {
    assert_all_surfaces(&sample_gotoe());
}

#[test]
fn goto_dp_round_trips_through_every_authoring_surface() {
    assert_all_surfaces(&ActionDetail::GoToDp {
        part: ObjectId::new(7, 0),
    });
}

#[test]
fn goto_e_and_goto_dp_refusals_leave_the_document_unchanged() {
    let deep_target = {
        let mut target = GoToETarget {
            relationship: GoToERelationship::Parent,
            name: None,
            page: None,
            annotation: None,
            target: None,
        };
        for _ in 0..64 {
            target = GoToETarget {
                relationship: GoToERelationship::Parent,
                name: None,
                page: None,
                annotation: None,
                target: Some(Box::new(target)),
            };
        }
        target
    };
    let base_destination = RemoteDestination {
        page: Some(0),
        kind: DestinationKind::Fit,
        name: None,
    };
    let invalid = [
        (
            "empty file",
            ActionDetail::GoToE {
                file: String::new(),
                destination: base_destination.clone(),
                new_window: false,
                target: None,
            },
        ),
        (
            "missing destination",
            ActionDetail::GoToE {
                file: "x.pdf".into(),
                destination: RemoteDestination {
                    page: None,
                    kind: DestinationKind::Unknown,
                    name: None,
                },
                new_window: false,
                target: None,
            },
        ),
        (
            "parent with name",
            ActionDetail::GoToE {
                file: "x.pdf".into(),
                destination: base_destination.clone(),
                new_window: false,
                target: Some(GoToETarget {
                    relationship: GoToERelationship::Parent,
                    name: Some("bad".into()),
                    page: None,
                    annotation: None,
                    target: None,
                }),
            },
        ),
        (
            "child without annotation",
            ActionDetail::GoToE {
                file: "x.pdf".into(),
                destination: base_destination.clone(),
                new_window: false,
                target: Some(GoToETarget {
                    relationship: GoToERelationship::Child,
                    name: None,
                    page: Some(GoToETargetPage::Page(0)),
                    annotation: None,
                    target: None,
                }),
            },
        ),
        (
            "deep chain",
            ActionDetail::GoToE {
                file: "x.pdf".into(),
                destination: base_destination,
                new_window: false,
                target: Some(deep_target),
            },
        ),
    ];
    for (label, action) in invalid {
        let mut edit = MutableDocument::new(base_document());
        assert!(
            edit.set_field_action("Name", &action).is_err(),
            "{label} accepted"
        );
        assert!(
            edit.add_link_annotation_with_action(0, Rect::new(10.0, 10.0, 50.0, 30.0), &action)
                .is_err(),
            "{label} accepted on a link"
        );
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        assert_eq!(
            reopened.form_field_action("Name").expect("field"),
            None,
            "{label} changed the field"
        );
    }

    let mut edit = MutableDocument::new(base_document());
    let unknown = ActionDetail::GoToDp {
        part: ObjectId::new(99, 0),
    };
    assert!(edit.set_field_action("Name", &unknown).is_err());
    assert!(
        edit.add_link_annotation_with_action(0, Rect::new(10.0, 10.0, 50.0, 30.0), &unknown)
            .is_err()
    );
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.form_field_action("Name").expect("field"), None);
    let page = reopened.page(0).expect("page");
    assert!(
        reopened
            .link_actions_detail_on(&page)
            .expect("links")
            .is_empty()
    );

    let untyped = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R /DPartRoot << /DPartRootNode 6 0 R >> >>"
            .into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>".into(),
        "<< /Fields [5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 100 30] /P 3 0 R >>"
            .into(),
        "<< /Type /Thing >>".into(),
    ]))
    .expect("opens");
    let mut edit = MutableDocument::new(untyped);
    let error = edit
        .set_field_action(
            "Name",
            &ActionDetail::GoToDp {
                part: ObjectId::new(6, 0),
            },
        )
        .expect_err("untyped part");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "a /GoToDp action's part is not a /DPart dictionary"
        ),
        "{error:?}"
    );
}
