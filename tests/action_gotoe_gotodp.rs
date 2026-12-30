//! Embedded-file `/GoToE` and PDF 2.0 `/GoToDp` action reads.

use pdf2::{
    Action, ActionDetail, DestinationKind, Document, Error, ExtendedAction, ExtendedActionStep,
    GoToDpAction, GoToDpTarget, GoToEAction, GoToETarget, GoToETargetAnnotation, GoToETargetPage,
    GoToETargetRelation, ObjectId, RemoteDestination,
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

fn read_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 9 0 R /OpenAction 11 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoToE /F << /UF (target.pdf) /F (ignored.pdf) >> /D [2 /Fit] /NewWindow true /T << /R /P >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /A << /S /GoToE /D (Chapter 1) /T << /R /C /N (Embedded document) /T << /R /C /P (A destination name) /A (annotName) >> >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 0 30 10] /A << /S /GoToE /D (Chapter 1) /T << /R /C /P 2 /A 0 >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [30 0 40 10] /A << /S /GoToDp /Dp 8 0 R >> >>"
            .to_owned(),
        "<< /Type /DPart >>".to_owned(),
        "<< /Fields [10 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 50 20] /P 3 0 R /A << /S /GoToDp /Dp (part.name) >> >>".to_owned(),
        "<< /S /GoToE /F (root.pdf) /D [0 /XYZ null null 1] /T << /R /C /N (Inside) >> >>"
            .to_owned(),
    ])
}

#[test]
fn gotoe_and_gotodp_read_through_links_open_and_fields() {
    let bytes = read_fixture();
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    let links = document
        .link_actions_extended_on(&page)
        .expect("extended links");
    assert_eq!(links.len(), 4);
    assert_eq!(links[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(
        links[0].action.action,
        ExtendedAction::GoToE(GoToEAction {
            file: Some("target.pdf".to_owned()),
            destination: RemoteDestination {
                page: Some(2),
                kind: DestinationKind::Fit,
                name: None,
            },
            new_window: true,
            target: Some(GoToETarget {
                relation: GoToETargetRelation::Parent,
                name: None,
                page: None,
                annotation: None,
                next: None,
            }),
        })
    );
    assert_eq!(
        links[1].action.action,
        ExtendedAction::GoToE(GoToEAction {
            file: None,
            destination: RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some("Chapter 1".to_owned()),
            },
            new_window: false,
            target: Some(GoToETarget {
                relation: GoToETargetRelation::Child,
                name: Some("Embedded document".to_owned()),
                page: None,
                annotation: None,
                next: Some(Box::new(GoToETarget {
                    relation: GoToETargetRelation::Child,
                    name: None,
                    page: Some(GoToETargetPage::Named("A destination name".to_owned())),
                    annotation: Some(GoToETargetAnnotation::Named("annotName".to_owned())),
                    next: None,
                })),
            }),
        })
    );
    assert_eq!(
        links[2].action.action,
        ExtendedAction::GoToE(GoToEAction {
            file: None,
            destination: RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some("Chapter 1".to_owned()),
            },
            new_window: false,
            target: Some(GoToETarget {
                relation: GoToETargetRelation::Child,
                name: None,
                page: Some(GoToETargetPage::Page(2)),
                annotation: Some(GoToETargetAnnotation::Index(0)),
                next: None,
            }),
        })
    );
    assert_eq!(
        links[3].action.action,
        ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(8, 0)),
        })
    );
    assert_eq!(
        document.open_action_extended().expect("open action"),
        Some(ExtendedActionStep {
            action: ExtendedAction::GoToE(GoToEAction {
                file: Some("root.pdf".to_owned()),
                destination: RemoteDestination {
                    page: Some(0),
                    kind: DestinationKind::Xyz,
                    name: None,
                },
                new_window: false,
                target: Some(GoToETarget {
                    relation: GoToETargetRelation::Child,
                    name: Some("Inside".to_owned()),
                    page: None,
                    annotation: None,
                    next: None,
                }),
            }),
            next: Vec::new(),
        })
    );
    assert_eq!(
        document
            .field_action_extended("Name")
            .expect("field action"),
        Some(ExtendedActionStep {
            action: ExtendedAction::GoToDp(GoToDpAction {
                target: GoToDpTarget::Name("part.name".to_owned()),
            }),
            next: Vec::new(),
        })
    );
    assert_eq!(
        document.link_actions_extended().expect("all links").len(),
        4
    );
    // The existing models keep their exhaustive shape: unknown kinds stay
    // `Other("other")`.
    assert_eq!(
        document.open_action_detail().expect("legacy open"),
        Some(Action::Other("other"))
    );
    let legacy = document
        .link_actions_detail_on(&page)
        .expect("legacy links");
    assert!(
        legacy
            .iter()
            .all(|link| { link.action == ActionDetail::Action(Action::Other("other")) })
    );
}

fn one_link(action: &str, extra: &[&str]) -> Document {
    let objects = alloc_objects(action, extra);
    Document::open(build_pdf(&objects)).expect("opens")
}

fn alloc_objects(action: &str, extra: &[&str]) -> Vec<String> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
    ];
    objects.extend(extra.iter().map(|body| (*body).to_owned()));
    objects
}

fn link_error(action: &str) -> Error {
    let document = one_link(action, &[]);
    let page = document.page(0).expect("page");
    document
        .link_actions_extended_on(&page)
        .expect_err("refused")
}

#[test]
fn malformed_gotoe_and_gotodp_shapes_are_refused() {
    for action in [
        "<< /S /GoToE /T << /R /P >> >>",
        "<< /S /GoToE /D (x) >>",
        "<< /S /GoToE /F 42 /D (x) /T << /R /P >> >>",
        "<< /S /GoToE /D (x) /T (str) >>",
        "<< /S /GoToE /D (x) /T << >> >>",
        "<< /S /GoToE /D (x) /T << /R /X >> >>",
        "<< /S /GoToE /D (x) /T << /R (P) >> >>",
        "<< /S /GoToE /D (x) /T << /R /C /N 42 >> >>",
        "<< /S /GoToE /D (x) /T << /R /C /P true >> >>",
        "<< /S /GoToE /D (x) /T << /R /C /P -1 /A 0 >> >>",
        "<< /S /GoToE /D (x) /T << /R /C /A true >> >>",
        "<< /S /GoToE /D (x) /T << /R /C >> >>",
        "<< /S /GoToE /D (x) /T << /R /C /P 0 >> >>",
        "<< /S /GoToE /D (x) /NewWindow (yes) /T << /R /P >> >>",
        "<< /S /GoToE /D true /T << /R /P >> >>",
        "<< /S /GoToDp >>",
        "<< /S /GoToDp /Dp 42 >>",
        "<< /S /GoToDp /Dp [] >>",
        "<< /S /GoToDp /Dp true >>",
    ] {
        let error = link_error(action);
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{action}: {error:?}"
        );
    }
    let document = one_link("<< /S /GoToDp /Dp 5 0 R >>", &["42"]);
    let page = document.page(0).expect("page");
    let error = document
        .link_actions_extended_on(&page)
        .expect_err("non-dictionary target");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    let document = one_link("<< /S /GoToDp /Dp 99 0 R >>", &[]);
    let page = document.page(0).expect("page");
    let error = document
        .link_actions_extended_on(&page)
        .expect_err("missing target");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn gotodp_reference_requires_dpart_type() {
    let valid = one_link("<< /S /GoToDp /Dp 5 0 R >>", &["<< /Type /DPart >>"]);
    let page = valid.page(0).expect("page");
    let links = valid.link_actions_extended_on(&page).expect("reads");
    assert_eq!(
        links[0].action.action,
        ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(5, 0)),
        })
    );

    let indirect_valid = one_link(
        "<< /S /GoToDp /Dp 5 0 R >>",
        &["<< /Type 6 0 R >>", "/DPart"],
    );
    let page = indirect_valid.page(0).expect("page");
    let links = indirect_valid
        .link_actions_extended_on(&page)
        .expect("indirect type reads");
    assert_eq!(
        links[0].action.action,
        ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Reference(ObjectId::new(5, 0)),
        })
    );

    for (target, extra, needle) in [
        ("<< /Type /Page >>", "wrong type", "/Type /DPart"),
        ("<< /Foo /Bar >>", "missing type", "needs /Type /DPart"),
        ("<< /Type (DPart) >>", "string type", "/Type must be a name"),
        ("<< /Type 42 >>", "integer type", "/Type must be a name"),
    ] {
        let document = one_link("<< /S /GoToDp /Dp 5 0 R >>", &[target]);
        let page = document.page(0).expect("page");
        let error = document.link_actions_extended_on(&page).expect_err(extra);
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{extra}: {error:?}"
        );
        assert!(error.to_string().contains(needle), "{extra}: {error}");
    }

    let indirect_wrong = one_link(
        "<< /S /GoToDp /Dp 5 0 R >>",
        &["<< /Type 6 0 R >>", "/Page"],
    );
    let page = indirect_wrong.page(0).expect("page");
    let error = indirect_wrong
        .link_actions_extended_on(&page)
        .expect_err("indirect wrong type");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert!(error.to_string().contains("/Type /DPart"), "{error}");

    let indirect_non_name = one_link(
        "<< /S /GoToDp /Dp 5 0 R >>",
        &["<< /Type 6 0 R >>", "(DPart)"],
    );
    let page = indirect_non_name.page(0).expect("page");
    let error = indirect_non_name
        .link_actions_extended_on(&page)
        .expect_err("indirect non-name type");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert!(
        error.to_string().contains("/Type must be a name"),
        "{error}"
    );

    let malformed_type = one_link("<< /S /GoToDp /Dp 5 0 R >>", &["<< /Type 99 0 R >>"]);
    let page = malformed_type.page(0).expect("page");
    let error = malformed_type
        .link_actions_extended_on(&page)
        .expect_err("dangling type reference");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn empty_gotoe_file_and_gotodp_names_are_refused() {
    for action in [
        "<< /S /GoToE /F () /D (x) /T << /R /P >> >>",
        "<< /S /GoToE /F << /UF () /F (ignored.pdf) >> /D (x) /T << /R /P >> >>",
        "<< /S /GoToDp /Dp () >>",
        "<< /S /GoToDp /Dp / >>",
    ] {
        let error = link_error(action);
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{action}: {error:?}"
        );
        assert!(error.to_string().contains("is empty"), "{action}: {error}");
    }
    let document = one_link("<< /S /GoToDp /Dp /Cover >>", &[]);
    let page = document.page(0).expect("page");
    let links = document
        .link_actions_extended_on(&page)
        .expect("non-empty name reads");
    assert_eq!(
        links[0].action.action,
        ExtendedAction::GoToDp(GoToDpAction {
            target: GoToDpTarget::Name("Cover".to_owned()),
        })
    );
}

fn target_chain(depth: usize) -> String {
    if depth == 1 {
        "<< /R /P >>".to_owned()
    } else {
        format!("<< /R /P /T {} >>", target_chain(depth - 1))
    }
}

fn chain_len(mut target: &GoToETarget) -> usize {
    let mut count = 1;
    while let Some(next) = &target.next {
        count += 1;
        target = next;
    }
    count
}

#[test]
fn gotoe_target_cycles_depth_and_entry_caps_are_refused() {
    let cyclic = one_link(
        "<< /S /GoToE /D (x) /T 5 0 R >>",
        &["<< /R /P /T 6 0 R >>", "<< /R /P /T 5 0 R >>"],
    );
    let page = cyclic.page(0).expect("page");
    let error = cyclic
        .link_actions_extended_on(&page)
        .expect_err("cycle refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert!(error.to_string().contains("cyclic"), "{error}");

    let at_limit = one_link(
        &format!("<< /S /GoToE /D (x) /T {} >>", target_chain(16)),
        &[],
    );
    let page = at_limit.page(0).expect("page");
    let links = at_limit
        .link_actions_extended_on(&page)
        .expect("depth limit reads");
    let ExtendedAction::GoToE(action) = &links[0].action.action else {
        panic!("expected GoToE");
    };
    assert_eq!(chain_len(action.target.as_ref().expect("target")), 16);
    let too_deep = one_link(
        &format!("<< /S /GoToE /D (x) /T {} >>", target_chain(17)),
        &[],
    );
    let page = too_deep.page(0).expect("page");
    let error = too_deep
        .link_actions_extended_on(&page)
        .expect_err("depth refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert!(error.to_string().contains("nested too deeply"), "{error}");

    let mut target = String::from("<< /R /P");
    for index in 0..4096 {
        target.push_str(&format!(" /K{index} 0"));
    }
    target.push_str(" >>");
    let document = one_link("<< /S /GoToE /D (x) /T 5 0 R >>", &[&target]);
    let page = document.page(0).expect("page");
    let error = document
        .link_actions_extended_on(&page)
        .expect_err("target entry cap refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a /GoToE target dictionary's entries",
                limit: 4096
            }
        ),
        "{error:?}"
    );

    let next_cap = |entries: usize| {
        let next = vec!["5 0 R"; entries].join(" ");
        let action = format!("<< /S /GoToE /D (x) /T << /R /P >> /Next [{next}] >>");
        one_link(&action, &["<< /S /GoToDp /Dp (part) >>"])
    };
    let at_cap = next_cap(4095);
    let page = at_cap.page(0).expect("page");
    let links = at_cap
        .link_actions_extended_on(&page)
        .expect("next cap reads");
    assert_eq!(links[0].action.next.len(), 4095);
    let over_cap = next_cap(4096);
    let page = over_cap.page(0).expect("page");
    let error = over_cap
        .link_actions_extended_on(&page)
        .expect_err("next cap refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "action /Next chain entries",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}
