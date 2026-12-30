//! Authoring round trips and refusals for `/GoToE` and `/GoToDp` actions.

use pdf2::{
    Action, ActionDetail, DestinationKind, Document, ExtendedAction, ExtendedActionStep,
    GoToDpAction, GoToDpTarget, GoToEAction, GoToETarget, GoToETargetAnnotation, GoToETargetPage,
    GoToETargetRelation, MutableDocument, ObjectId, Rect, RemoteDestination,
};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

fn author_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [7 0 R] >>".to_owned(),
        "<< /Type /DPart >>".to_owned(),
        "<< /Fields [6 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 50 20] /P 3 0 R >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://old.example) >> >>".to_owned(),
        "42".to_owned(),
        "<< /Type /Page >>".to_owned(),
        "<< /Foo /Bar >>".to_owned(),
        "<< /Type (DPart) >>".to_owned(),
        "<< /Type 99 0 R >>".to_owned(),
    ])
}

fn parent_target() -> GoToETarget {
    GoToETarget {
        relation: GoToETargetRelation::Parent,
        name: None,
        page: None,
        annotation: None,
        next: None,
    }
}

fn gotoe_step(
    file: Option<&str>,
    target: GoToETarget,
    next: Vec<ExtendedActionStep>,
) -> ExtendedActionStep {
    ExtendedActionStep {
        action: ExtendedAction::GoToE(GoToEAction {
            file: file.map(str::to_owned),
            destination: RemoteDestination {
                page: Some(1),
                kind: DestinationKind::Xyz,
                name: None,
            },
            new_window: false,
            target: Some(target),
        }),
        next,
    }
}

#[test]
fn extended_actions_author_round_trip_and_reset() {
    let part_id = ObjectId::new(4, 0);
    let nested = GoToETarget {
        relation: GoToETargetRelation::Child,
        name: None,
        page: Some(GoToETargetPage::Page(1)),
        annotation: Some(GoToETargetAnnotation::Index(2)),
        next: None,
    };
    let target = GoToETarget {
        relation: GoToETargetRelation::Child,
        name: Some("Embedded".to_owned()),
        page: None,
        annotation: None,
        next: Some(Box::new(nested)),
    };
    let open_step = ExtendedActionStep {
        action: ExtendedAction::GoToE(GoToEAction {
            file: Some("root.pdf".to_owned()),
            destination: RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some("Start".to_owned()),
            },
            new_window: true,
            target: Some(target),
        }),
        next: vec![ExtendedActionStep {
            action: ExtendedAction::GoToDp(GoToDpAction {
                target: GoToDpTarget::Reference(part_id),
            }),
            next: Vec::new(),
        }],
    };
    let field_step = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Name("Cover".to_owned()),
        }),
        next: vec![ExtendedActionStep {
            action: ExtendedAction::Detail(ActionDetail::Action(Action::Uri(
                "https://follow.example".to_owned(),
            ))),
            next: Vec::new(),
        }],
    };
    let link_step = gotoe_step(
        None,
        parent_target(),
        vec![ExtendedActionStep {
            action: ExtendedAction::GoToDp(GoToDpAction {
                target: GoToDpTarget::Reference(part_id),
            }),
            next: Vec::new(),
        }],
    );

    let fixture = author_fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    edit.set_open_action_extended(&open_step)
        .expect("open action");
    edit.set_field_action_extended("Name", &field_step)
        .expect("field action");
    edit.set_link_action_extended(0, 0, &link_step)
        .expect("link action");
    edit.add_link_annotation_extended(0, Rect::new(10.0, 10.0, 80.0, 30.0), &open_step)
        .expect("added link");
    let saved = edit.save_incremental().expect("save");

    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.open_action_extended().expect("open read"),
        Some(open_step.clone())
    );
    assert_eq!(
        reopened.field_action_extended("Name").expect("field read"),
        Some(field_step.clone())
    );
    let page = reopened.page(0).expect("page");
    let links = reopened
        .link_actions_extended_on(&page)
        .expect("links read");
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].action, link_step);
    assert_eq!(links[1].action, open_step);

    let mut reset = MutableDocument::new(Document::open(&saved[..]).expect("reopen reset"));
    reset.clear_open_action().expect("clear open");
    reset.clear_field_action("Name").expect("clear field");
    reset.clear_link_action(0, 0).expect("clear link");
    let saved = reset.save_incremental().expect("save reset");
    let reopened = Document::open(&saved[..]).expect("reopen reset");
    assert_eq!(reopened.open_action_extended().expect("open"), None);
    assert_eq!(reopened.field_action_extended("Name").expect("field"), None);
    let page = reopened.page(0).expect("page");
    let links = reopened
        .link_actions_extended_on(&page)
        .expect("links read");
    assert_eq!(
        links[0].action.action,
        ExtendedAction::Detail(ActionDetail::Action(Action::Other("none")))
    );
    assert_eq!(links[1].action, open_step);
}

fn deep_target(depth: usize) -> GoToETarget {
    if depth == 1 {
        parent_target()
    } else {
        GoToETarget {
            relation: GoToETargetRelation::Parent,
            name: None,
            page: None,
            annotation: None,
            next: Some(Box::new(deep_target(depth - 1))),
        }
    }
}

fn deep_next(depth: usize) -> ExtendedActionStep {
    let mut step = ExtendedActionStep {
        action: ExtendedAction::Detail(ActionDetail::Action(Action::Named("LastPage".to_owned()))),
        next: Vec::new(),
    };
    for _ in 0..depth {
        step = ExtendedActionStep {
            action: ExtendedAction::Detail(ActionDetail::Action(Action::Uri(
                "https://x.example".to_owned(),
            ))),
            next: vec![step],
        };
    }
    step
}

#[test]
fn extended_authoring_refuses_before_mutating() {
    let fixture = author_fixture();
    let open_step = gotoe_step(Some("root.pdf"), parent_target(), Vec::new());
    let field_step = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Name("Cover".to_owned()),
        }),
        next: Vec::new(),
    };
    let link_step = gotoe_step(Some("root.pdf"), parent_target(), Vec::new());
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    edit.set_open_action_extended(&open_step).expect("set open");
    edit.set_field_action_extended("Name", &field_step)
        .expect("set field");
    edit.set_link_action_extended(0, 0, &link_step)
        .expect("set link");

    let empty_destination = ExtendedActionStep {
        action: ExtendedAction::GoToE(GoToEAction {
            file: Some("root.pdf".to_owned()),
            destination: RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: None,
            },
            new_window: false,
            target: Some(parent_target()),
        }),
        next: Vec::new(),
    };
    let no_file_or_target = ExtendedActionStep {
        action: ExtendedAction::GoToE(GoToEAction {
            file: None,
            destination: RemoteDestination {
                page: Some(0),
                kind: DestinationKind::Fit,
                name: None,
            },
            new_window: false,
            target: None,
        }),
        next: Vec::new(),
    };
    let child_without_location = ExtendedActionStep {
        action: ExtendedAction::GoToE(GoToEAction {
            file: Some("root.pdf".to_owned()),
            destination: RemoteDestination {
                page: Some(0),
                kind: DestinationKind::Fit,
                name: None,
            },
            new_window: false,
            target: Some(GoToETarget {
                relation: GoToETargetRelation::Child,
                name: None,
                page: None,
                annotation: None,
                next: None,
            }),
        }),
        next: Vec::new(),
    };
    let deep = gotoe_step(Some("root.pdf"), deep_target(17), Vec::new());
    let deep_chain = gotoe_step(Some("root.pdf"), parent_target(), vec![deep_next(16)]);
    let empty_name = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Name(String::new()),
        }),
        next: Vec::new(),
    };
    let missing_part = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(99, 0)),
        }),
        next: Vec::new(),
    };
    let non_dict_part = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(8, 0)),
        }),
        next: Vec::new(),
    };
    let wrong_type_part = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(9, 0)),
        }),
        next: Vec::new(),
    };
    let missing_type_part = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(10, 0)),
        }),
        next: Vec::new(),
    };
    let non_name_type_part = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(11, 0)),
        }),
        next: Vec::new(),
    };
    let malformed_type_part = ExtendedActionStep {
        action: ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(12, 0)),
        }),
        next: Vec::new(),
    };

    for invalid in [
        &empty_destination,
        &no_file_or_target,
        &child_without_location,
        &deep,
        &deep_chain,
        &empty_name,
        &missing_part,
        &non_dict_part,
        &wrong_type_part,
        &missing_type_part,
        &non_name_type_part,
        &malformed_type_part,
    ] {
        assert!(edit.set_open_action_extended(invalid).is_err(), "open");
        assert!(
            edit.set_field_action_extended("Name", invalid).is_err(),
            "field"
        );
        assert!(
            edit.set_link_action_extended(0, 0, invalid).is_err(),
            "link"
        );
        assert!(
            edit.add_link_annotation_extended(0, Rect::new(1.0, 1.0, 5.0, 5.0), invalid)
                .is_err(),
            "add link"
        );
    }
    let saved = edit.save_incremental().expect("save after refusals");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.open_action_extended().expect("open"),
        Some(open_step)
    );
    assert_eq!(
        reopened.field_action_extended("Name").expect("field"),
        Some(field_step)
    );
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_extended_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].action, link_step);
}

#[test]
fn non_empty_gotoe_file_and_gotodp_name_round_trip() {
    let step = ExtendedActionStep {
        action: ExtendedAction::GoToE(GoToEAction {
            file: Some("root.pdf".to_owned()),
            destination: RemoteDestination {
                page: Some(0),
                kind: DestinationKind::Xyz,
                name: None,
            },
            new_window: false,
            target: Some(parent_target()),
        }),
        next: vec![ExtendedActionStep {
            action: ExtendedAction::GoToDp(GoToDpAction {
                target: GoToDpTarget::Name("Cover".to_owned()),
            }),
            next: Vec::new(),
        }],
    };
    let fixture = author_fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    edit.set_open_action_extended(&step).expect("set open");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.open_action_extended().expect("open"), Some(step));
}
