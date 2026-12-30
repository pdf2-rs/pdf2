//! Action `/Next` chain reads and authoring (§12.6.2).

use pdf2::{
    Action, ActionDetail, ActionStep, ActionStepOutlineEntry, Destination, DestinationKind,
    Document, Error, MutableDocument, Rect,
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

fn uri_step(uri: &str) -> ActionStep {
    ActionStep {
        action: ActionDetail::Action(Action::Uri(uri.to_owned())),
        next: Vec::new(),
    }
}

fn named_step(name: &str) -> ActionStep {
    ActionStep {
        action: ActionDetail::Action(Action::Named(name.to_owned())),
        next: Vec::new(),
    }
}

fn chain_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R /Outlines 14 0 R /OpenAction 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [7 0 R 8 0 R] >>".to_owned(),
        "<< /S /URI /URI (https://open.example) /Next 9 0 R >>".to_owned(),
        "<< /Fields [6 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 50 20] /P 3 0 R /A << /S /URI /URI (https://field.example) /Next [10 0 R 11 0 R] >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Named /N /NextPage /Next 12 0 R >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /A << /S /URI /URI (https://plain.example) >> >>".to_owned(),
        "<< /S /Named /N /FirstPage /Next << /S /URI /URI (https://nested.example) /Next [13 0 R] >> >>".to_owned(),
        "<< /S /URI /URI (https://field-next.example) >>".to_owned(),
        "<< /S /Named /N /LastPage >>".to_owned(),
        "<< /S /Named /N /LastPage >>".to_owned(),
        "<< /S /GoTo /D [3 0 R /Fit] >>".to_owned(),
        "<< /Type /Outlines /First 15 0 R /Last 15 0 R /Count 1 >>".to_owned(),
        "<< /Title (Chain) /Parent 14 0 R /A << /S /URI /URI (https://outline.example) /Next [12 0 R] >> >>".to_owned(),
    ])
}

fn form_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        "<< /Fields [5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 50 20] /P 3 0 R >>"
            .to_owned(),
    ])
}

fn outline_entry(action: ActionStep) -> ActionStepOutlineEntry {
    ActionStepOutlineEntry {
        title: "Chain".to_owned(),
        destination: None,
        action: Some(action),
        open: false,
        bold: false,
        italic: false,
        children: Vec::new(),
    }
}

#[test]
fn next_chains_read_from_open_link_field_and_outline_actions() {
    let fixture = chain_fixture();
    let document = Document::open(&fixture[..]).expect("opens");
    let open = document
        .open_action_with_next()
        .expect("open action")
        .expect("present");
    assert_eq!(
        open,
        ActionStep {
            action: ActionDetail::Action(Action::Uri("https://open.example".to_owned())),
            next: vec![ActionStep {
                action: ActionDetail::Action(Action::Named("FirstPage".to_owned())),
                next: vec![ActionStep {
                    action: ActionDetail::Action(Action::Uri("https://nested.example".to_owned())),
                    next: vec![ActionStep {
                        action: ActionDetail::Action(Action::GoTo(Destination {
                            page: Some(0),
                            page_ref: Some(pdf2::ObjectId::new(3, 0)),
                            kind: DestinationKind::Fit,
                        })),
                        next: Vec::new(),
                    }],
                }],
            }],
        }
    );

    let page = document.page(0).expect("page");
    let links = document
        .link_actions_with_next_on(&page)
        .expect("page links");
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].id, Some(pdf2::ObjectId::new(7, 0)));
    assert_eq!(
        links[0].action,
        ActionStep {
            action: ActionDetail::Action(Action::Named("NextPage".to_owned())),
            next: vec![named_step("LastPage")],
        }
    );
    assert_eq!(links[1].action, uri_step("https://plain.example"));
    assert_eq!(
        document.link_actions_with_next().expect("all links").len(),
        2
    );

    assert_eq!(
        document
            .field_action_with_next("Name")
            .expect("field action"),
        Some(ActionStep {
            action: ActionDetail::Action(Action::Uri("https://field.example".to_owned())),
            next: vec![
                uri_step("https://field-next.example"),
                // Object 11 is the second /Next array entry.
                named_step("LastPage"),
            ],
        })
    );

    let outlines = document
        .outline_actions_with_next()
        .expect("outline actions");
    assert_eq!(outlines.len(), 1);
    assert_eq!(
        outlines[0].action,
        Some(ActionStep {
            action: ActionDetail::Action(Action::Uri("https://outline.example".to_owned())),
            next: vec![named_step("LastPage")],
        })
    );
}

#[test]
fn next_cycles_depth_and_entry_cap_are_refused() {
    let cyclic = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        "<< /S /URI /URI (https://a.example) /Next 5 0 R >>".to_owned(),
        "<< /S /URI /URI (https://b.example) /Next 4 0 R >>".to_owned(),
    ]);
    let document = Document::open(&cyclic[..]).expect("opens");
    let error = document.open_action_with_next().expect_err("cycle refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert!(error.to_string().contains("cyclic"), "{error}");

    fn nested(depth: usize) -> String {
        if depth == 1 {
            "<< /S /URI /URI (https://e.example) >>".to_owned()
        } else {
            format!(
                "<< /S /URI /URI (https://e.example) /Next {} >>",
                nested(depth - 1)
            )
        }
    }
    fn open_with(nested: String) -> Vec<u8> {
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
            nested,
        ])
    }
    let at_limit = open_with(nested(16));
    let document = Document::open(&at_limit[..]).expect("opens");
    let mut steps = document
        .open_action_with_next()
        .expect("reads")
        .expect("present");
    let mut count = 1;
    while let Some(child) = steps.next.first() {
        count += 1;
        steps = child.clone();
    }
    assert_eq!(count, 16);
    let too_deep = open_with(nested(17));
    let document = Document::open(&too_deep[..]).expect("opens");
    let error = document.open_action_with_next().expect_err("depth refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert!(error.to_string().contains("nested too deeply"), "{error}");

    fn open_with_next_entries(entries: usize) -> Vec<u8> {
        let next = vec!["5 0 R"; entries].join(" ");
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
            format!("<< /S /URI /URI (https://root.example) /Next [{next}] >>"),
            "<< /S /URI /URI (https://child.example) >>".to_owned(),
        ])
    }
    let at_cap = open_with_next_entries(4095);
    let document = Document::open(&at_cap[..]).expect("opens");
    let step = document
        .open_action_with_next()
        .expect("reads")
        .expect("present");
    assert_eq!(step.next.len(), 4095);
    let over_cap = open_with_next_entries(4096);
    let document = Document::open(&over_cap[..]).expect("opens");
    let error = document.open_action_with_next().expect_err("cap refused");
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

#[test]
fn action_chains_round_trip_through_authoring() {
    let chain = ActionStep {
        action: ActionDetail::Action(Action::Uri("https://root.example".to_owned())),
        next: vec![
            named_step("FirstPage"),
            ActionStep {
                action: ActionDetail::Action(Action::Uri("https://two.example".to_owned())),
                next: vec![named_step("LastPage")],
            },
        ],
    };
    let single = ActionStep {
        action: ActionDetail::Action(Action::Uri("https://single.example".to_owned())),
        next: vec![named_step("FirstPage")],
    };
    let mut edit = MutableDocument::new(Document::open(form_fixture()).expect("opens"));
    edit.set_open_action_with_next(&chain).expect("open chain");
    edit.set_field_action_with_next("Name", &chain)
        .expect("field chain");
    let rect = Rect::new(10.0, 10.0, 80.0, 30.0);
    edit.add_link_annotation_with_next(0, rect, &single)
        .expect("single link chain");
    edit.add_link_annotation_with_next(0, rect, &single)
        .expect("second single link chain");
    edit.set_link_action_with_next(0, 0, &chain)
        .expect("replace link chain");
    edit.set_outlines_with_action_steps(&[outline_entry(chain.clone())])
        .expect("outline chain");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.open_action_with_next().expect("open"),
        Some(chain.clone())
    );
    assert_eq!(
        reopened.field_action_with_next("Name").expect("field"),
        Some(chain.clone())
    );
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_with_next_on(&page).expect("links");
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].action, chain);
    assert_eq!(links[1].action, single);
    assert_eq!(
        reopened.outline_actions_with_next().expect("outlines")[0].action,
        Some(chain.clone())
    );

    let mut builder = Document::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder
        .set_outlines_with_action_steps(&[outline_entry(chain.clone())])
        .expect("builder outline chain");
    let built = Document::open(builder.save().expect("builder save")).expect("reopen built");
    assert_eq!(
        built.outline_actions_with_next().expect("built outlines")[0].action,
        Some(chain)
    );
}

#[test]
fn action_chain_authoring_refuses_before_mutating() {
    let valid = ActionStep {
        action: ActionDetail::Action(Action::Uri("https://valid.example".to_owned())),
        next: vec![named_step("FirstPage")],
    };
    let mut edit = MutableDocument::new(Document::open(form_fixture()).expect("opens"));
    edit.set_field_action_with_next("Name", &valid)
        .expect("valid field chain");
    edit.set_open_action_with_next(&valid)
        .expect("valid open chain");
    let rect = Rect::new(10.0, 10.0, 80.0, 30.0);
    edit.add_link_annotation_with_next(0, rect, &valid)
        .expect("valid link chain");
    edit.set_outlines_with_action_steps(&[outline_entry(valid.clone())])
        .expect("valid outline chain");
    let saved = edit.save_incremental().expect("save");

    let unsupported = ActionStep {
        action: ActionDetail::Action(Action::Uri("https://root.example".to_owned())),
        next: vec![ActionStep {
            action: ActionDetail::Action(Action::Other("other")),
            next: Vec::new(),
        }],
    };
    let mut deep = uri_step("https://deep.example");
    for _ in 0..16 {
        deep = ActionStep {
            action: ActionDetail::Action(Action::Uri("https://deep.example".to_owned())),
            next: vec![deep],
        };
    }
    let wide = ActionStep {
        action: ActionDetail::Action(Action::Uri("https://wide.example".to_owned())),
        next: (0..4096)
            .map(|_| uri_step("https://child.example"))
            .collect(),
    };

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    for invalid in [&unsupported, &deep, &wide] {
        assert!(
            edit.set_open_action_with_next(invalid).is_err(),
            "open refusal"
        );
        assert!(
            edit.set_field_action_with_next("Name", invalid).is_err(),
            "field refusal"
        );
        assert!(
            edit.set_link_action_with_next(0, 0, invalid).is_err(),
            "link refusal"
        );
        assert!(
            edit.add_link_annotation_with_next(0, Rect::new(1.0, 1.0, 5.0, 5.0), invalid)
                .is_err(),
            "add link refusal"
        );
        assert!(
            edit.set_outlines_with_action_steps(&[outline_entry(invalid.clone())])
                .is_err(),
            "outline refusal"
        );
    }
    let saved = edit.save_incremental().expect("save after refusals");
    let reopened = Document::open(&saved[..]).expect("reopen after refusals");
    assert_eq!(
        reopened.field_action_with_next("Name").expect("field"),
        Some(valid.clone())
    );
    assert_eq!(
        reopened.open_action_with_next().expect("open"),
        Some(valid.clone())
    );
    let page = reopened.page(0).expect("page");
    let links = reopened.link_actions_with_next_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].action, valid);
    assert_eq!(
        reopened.outline_actions_with_next().expect("outlines")[0].action,
        Some(valid)
    );
}

fn shared_chain_links(links: usize, next_entries: usize) -> Document {
    let annots = "4 0 R ".repeat(links);
    let children = "6 0 R ".repeat(next_entries);
    let bytes = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{annots}] >>"),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A 5 0 R >>".to_owned(),
        format!("<< /S /URI /URI (https://root.example) /Next [{children}] >>"),
        "<< /S /URI /URI (https://child.example) >>".to_owned(),
    ]);
    Document::open(&bytes[..]).expect("opens")
}

#[test]
fn shared_next_chains_are_charged_to_the_aggregate_budget() {
    let small = shared_chain_links(4, 3);
    let page = small.page(0).expect("page");
    let links = small
        .link_actions_with_next_on(&page)
        .expect("small shared chain reads");
    assert_eq!(links.len(), 4);
    assert_eq!(links[0].action.next.len(), 3);

    // 16 links × (1 root + 4095 /Next) = 65,536 steps, exactly the cap.
    let at_cap = shared_chain_links(16, 4095);
    let page = at_cap.page(0).expect("page");
    let links = at_cap
        .link_actions_with_next_on(&page)
        .expect("at cap reads");
    assert_eq!(links.len(), 16);
    assert_eq!(links[0].action.next.len(), 4095);

    let over = shared_chain_links(17, 4095);
    let page = over.page(0).expect("page");
    let error = over
        .link_actions_with_next_on(&page)
        .expect_err("over cap refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "action entries across a bulk read",
                limit,
            } if limit == pdf2::ACTION_AGGREGATE_MAX_ENTRIES
        ),
        "{error:?}"
    );
}
