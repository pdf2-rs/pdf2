//! Single-pass outline projection: fields, `/Next` actions, destination views,
//! styled colours, deep trees, cycles and error precedence.

use pdf2::{
    Action, ActionDetail, ActionStep, Destination, DestinationDetail, DestinationKind,
    DestinationViewDetail, Document, ObjectId, OutlineActionStepNode, OutlineDestinationDetail,
    OutlineItem, OutlineProjectionItem, StyledOutlineItem,
};

fn pdf<S: AsRef<str>>(objects: &[S]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{}\nendobj\n", index + 1, body.as_ref()).as_bytes(),
        );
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

fn assert_projection(
    projected: &[OutlineProjectionItem],
    outlines: &[OutlineItem],
    actions: &[OutlineActionStepNode],
    details: &[OutlineDestinationDetail],
    styled: &[StyledOutlineItem],
) {
    assert_eq!(projected.len(), outlines.len());
    assert_eq!(projected.len(), actions.len());
    assert_eq!(projected.len(), details.len());
    assert_eq!(projected.len(), styled.len());
    for index in 0..projected.len() {
        let item = &projected[index];
        let outline = &outlines[index];
        assert_eq!(item.title, outline.title);
        assert_eq!(item.open, outline.open);
        assert_eq!(item.bold, outline.bold);
        assert_eq!(item.italic, outline.italic);
        assert_eq!(
            item.destination.as_ref().map(|detail| &detail.destination),
            outline.destination.as_ref()
        );
        assert_eq!(item.destination, details[index].destination);
        assert_eq!(item.action, actions[index].action);
        assert_eq!(item.colour, styled[index].colour);
        assert_projection(
            &item.children,
            &outline.children,
            &actions[index].children,
            &details[index].children,
            &styled[index].children,
        );
    }
}

fn rich_fixture() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R /Dests << /Home [3 0 R /FitH 100] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (Chapter) /Dest [3 0 R /FitBH 42] /C [1 0.5 0] /F 2 /Count 1 \
/A << /S /URI /URI (https://first.example) /Next 10 0 R >> /First 6 0 R /Next 8 0 R >>",
        "<< /Title (Section) /Dest (Home) /C [0 0.25 1] /F 3 /First 7 0 R >>",
        "<< /Title (Leaf) /A << /S /GoTo /D [3 0 R /FitV 7] >> /C [0 0 0] >>",
        "<< /Title (Afterword) /A << /S /Named /N /NextPage >> /First 9 0 R >>",
        "<< /Title (Plain) /C null /A null >>",
        "<< /S /URI /URI (https://next.example) /Next [11 0 R 12 0 R] >>",
        "<< /S /Named /N /LastPage >>",
        "<< /S /URI /URI (https://second.example) >>",
    ])
}

#[test]
fn projection_matches_each_separate_reader_tree() {
    let document = Document::open(rich_fixture()).expect("opens");
    let projected = document.outline_projection().expect("projects");
    let outlines = document.outlines().expect("outlines");
    let actions = document.outline_actions_with_next().expect("actions");
    let details = document.outline_destinations_detail().expect("details");
    let styled = document.styled_outlines().expect("styled");
    assert_projection(&projected, &outlines, &actions, &details, &styled);

    assert_eq!(projected.len(), 2);
    assert_eq!(projected[0].title, "Chapter");
    assert!(projected[0].open && projected[0].bold && !projected[0].italic);
    assert_eq!(projected[0].colour, Some([1.0, 0.5, 0.0]));
    let root = projected[0].destination.as_ref().expect("root destination");
    assert_eq!(root.destination.page, Some(0));
    assert_eq!(root.destination.kind, DestinationKind::FitHorizontally);
    assert_eq!(root.view.form, "FitBH");
    assert_eq!(root.view.args, vec![Some(42.0)]);
    assert_eq!(
        projected[0].action,
        Some(ActionStep {
            action: ActionDetail::Action(Action::Uri("https://first.example".to_owned())),
            next: vec![ActionStep {
                action: ActionDetail::Action(Action::Uri("https://next.example".to_owned())),
                next: vec![
                    ActionStep {
                        action: ActionDetail::Action(Action::Named("LastPage".to_owned())),
                        next: Vec::new(),
                    },
                    ActionStep {
                        action: ActionDetail::Action(Action::Uri(
                            "https://second.example".to_owned(),
                        )),
                        next: Vec::new(),
                    },
                ],
            }],
        })
    );
    let section = &projected[0].children[0];
    assert_eq!(section.colour, Some([0.0, 0.25, 1.0]));
    let named = section.destination.as_ref().expect("named destination");
    assert_eq!(named.view.form, "FitH");
    assert_eq!(named.view.args, vec![Some(100.0)]);
    let leaf = &section.children[0];
    assert!(leaf.action.is_some());
    let leaf_destination = leaf.destination.as_ref().expect("goto destination");
    assert_eq!(leaf_destination.destination.page, Some(0));
    assert_eq!(
        leaf_destination.destination.kind,
        DestinationKind::FitVertically
    );
    assert_eq!(leaf_destination.view.form, "FitV");
    assert_eq!(leaf_destination.view.args, vec![Some(7.0)]);
    let afterword = &projected[1];
    assert!(afterword.destination.is_none());
    assert_eq!(afterword.colour, None);
    let plain = &afterword.children[0];
    assert_eq!(plain.title, "Plain");
    assert!(plain.destination.is_none() && plain.action.is_none() && plain.colour.is_none());
}

fn deep_outline_objects(levels: usize, leaf_first: bool) -> Vec<String> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        "<< /Type /Outlines /First 5 0 R >>".to_owned(),
    ];
    for level in 0..levels {
        let first = if level + 1 < levels {
            format!(" /First {} 0 R", 6 + level)
        } else if leaf_first {
            " /First 5 0 R".to_owned()
        } else {
            String::new()
        };
        objects.push(format!(
            "<< /Title (Level {level}) /Dest [3 0 R /Fit] /C [0 0 1]{first} >>"
        ));
    }
    objects
}

#[test]
fn projection_reads_deep_outlines_and_refuses_past_the_depth_cap() {
    let accepted = pdf(&deep_outline_objects(65, false));
    let document = Document::open(accepted).expect("opens");
    let projected = document.outline_projection().expect("reads deep outline");
    let mut items = projected.as_slice();
    for level in 0..65 {
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, format!("Level {level}"));
        assert_eq!(items[0].colour, Some([0.0, 0.0, 1.0]));
        let destination = items[0].destination.as_ref().expect("destination");
        assert_eq!(destination.view.form, "Fit");
        items = &items[0].children;
    }
    assert!(items.is_empty());

    let refused = pdf(&deep_outline_objects(65, true));
    let document = Document::open(refused).expect("opens");
    let error = document.outline_projection().expect_err("depth refused");
    let expected = document.outlines().expect_err("outline depth refused");
    assert_eq!(error.to_string(), expected.to_string());
    assert!(error.to_string().contains("nested too deeply"), "{error}");
}

#[test]
fn projection_action_errors_take_precedence_over_view_and_colour_errors() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (First) /Dest [3 0 R /XYZ 1 2] /C [2 0 0] /Next 6 0 R >>",
        "<< /Title (Second) /A 7 0 R >>",
        "<< /S /URI /URI (https://a.example) /Next 8 0 R >>",
        "<< /S /URI /URI (https://b.example) /Next 7 0 R >>",
    ]))
    .expect("opens");
    assert!(document.outlines().is_ok());
    assert!(document.outline_destinations_detail().is_err());
    assert!(document.styled_outlines().is_err());
    let expected = document
        .outline_actions_with_next()
        .expect_err("action cycle refused");
    let error = document
        .outline_projection()
        .expect_err("action error first");
    assert_eq!(error.to_string(), expected.to_string());
    assert!(error.to_string().contains("cyclic"), "{error}");
}

#[test]
fn projection_view_errors_take_precedence_over_colour_errors() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (First) /Dest [3 0 R /XYZ 1 2] /Next 6 0 R >>",
        "<< /Title (Second) /C [0 -1 0] >>",
    ]))
    .expect("opens");
    assert!(document.outlines().is_ok());
    assert!(document.outline_actions_with_next().is_ok());
    assert!(document.styled_outlines().is_err());
    let expected = document
        .outline_destinations_detail()
        .expect_err("malformed view refused");
    let error = document
        .outline_projection()
        .expect_err("view error after actions");
    assert_eq!(error.to_string(), expected.to_string());
    assert!(
        error.to_string().contains("wrong number of arguments"),
        "{error}"
    );
}

#[test]
fn projection_outline_errors_take_precedence_over_recorded_action_errors() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (First) /A 6 0 R /Next 8 0 R >>",
        "<< /S /URI /URI (https://a.example) /Next 7 0 R >>",
        "<< /S /URI /URI (https://b.example) /Next 6 0 R >>",
        "42",
    ]))
    .expect("opens");
    let expected = document.outlines().expect_err("outline item refused");
    assert!(document.outline_actions_with_next().is_err());
    let error = document
        .outline_projection()
        .expect_err("outline error still first");
    assert_eq!(error.to_string(), expected.to_string());
    assert!(
        error
            .to_string()
            .contains("an outline item is not a dictionary"),
        "{error}"
    );
}

#[test]
fn projection_stops_at_a_next_cycle_like_outlines() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (A) /Dest [3 0 R /Fit] /C [1 0 0] /Next 6 0 R >>",
        "<< /Title (B) /Next 5 0 R >>",
    ]))
    .expect("opens");
    let projected = document.outline_projection().expect("cycle stops");
    let titles: Vec<&str> = projected.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, ["A", "B"]);
    assert_eq!(projected[0].colour, Some([1.0, 0.0, 0.0]));
    assert_eq!(
        projected[0]
            .destination
            .as_ref()
            .expect("destination")
            .view
            .form,
        "Fit"
    );
    assert!(projected[1].destination.is_none());
    let outlines = document.outlines().expect("outlines");
    assert_eq!(outlines.len(), 2);
}

#[test]
fn projection_reads_named_and_null_destinations_and_null_fields() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R /Dests 8 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (Named) /Dest (Home) /C null /A null /Next 6 0 R >>",
        "<< /Title (Nulls) /Dest null /Count null /F null /Next 7 0 R >>",
        "<< /Title (Blank) >>",
        "<< /Home [3 0 R /FitR 1 2 3 4] >>",
    ]))
    .expect("opens");
    let projected = document.outline_projection().expect("projects");
    assert_projection(
        &projected,
        &document.outlines().expect("outlines"),
        &document.outline_actions_with_next().expect("actions"),
        &document.outline_destinations_detail().expect("details"),
        &document.styled_outlines().expect("styled"),
    );
    assert_eq!(projected.len(), 3);
    assert_eq!(
        projected[0].destination,
        Some(DestinationDetail {
            destination: Destination {
                page: Some(0),
                page_ref: Some(ObjectId::new(3, 0)),
                kind: DestinationKind::FitRectangle,
            },
            view: DestinationViewDetail {
                form: "FitR".to_owned(),
                args: vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)],
            },
        })
    );
    assert!(projected[0].action.is_none() && projected[0].colour.is_none());
    assert_eq!(
        projected[1].destination,
        Some(DestinationDetail {
            destination: Destination {
                page: None,
                page_ref: None,
                kind: DestinationKind::Unknown,
            },
            view: DestinationViewDetail {
                form: "Unknown".to_owned(),
                args: Vec::new(),
            },
        })
    );
    assert!(!projected[1].open && !projected[1].bold && !projected[1].italic);
    assert!(projected[1].action.is_none() && projected[1].colour.is_none());
    assert!(projected[2].destination.is_none());
    assert!(projected[2].action.is_none() && projected[2].colour.is_none());
    assert!(projected.iter().all(|item| item.children.is_empty()));
}

#[test]
fn projection_is_empty_without_outlines_or_with_null_outlines() {
    let absent = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert!(absent.outline_projection().expect("absent").is_empty());
    let direct = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines null >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert!(direct.outline_projection().expect("null").is_empty());
    let indirect = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "null",
    ]))
    .expect("opens");
    assert!(
        indirect
            .outline_projection()
            .expect("indirect null")
            .is_empty()
    );
}

#[test]
fn projection_refuses_a_malformed_colour_alone() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R >>",
        "<< /Title (Bad) /C (red) >>",
    ]))
    .expect("opens");
    let expected = document.styled_outlines().expect_err("colour refused");
    let error = document.outline_projection().expect_err("colour refused");
    assert_eq!(error.to_string(), expected.to_string());
}
