//! Page `/PresSteps` sub-page navigation chains: reading and authoring
//! (§12.4.4.2, Table 163).

use pdf2::{
    ACTION_AGGREGATE_MAX_ENTRIES, Action, ActionDetail, Destination, DestinationKind, Document,
    DocumentBuilder, Error, MutableDocument, ObjectId, PRESSTEPS_MAX_NODES, PresentationStepEntry,
    Rect,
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

fn basic_page(page_extra: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {page_extra} >>"),
    ])
}

fn chain_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /PresSteps 4 0 R /Tabs /R /Dur 5 >>"
            .to_owned(),
        "<< /Type /NavNode /Dur 1.5 /NA << /S /URI /URI (https://one.example) >> /PA << /S /Named /N /FirstPage >> /Next 5 0 R >>"
            .to_owned(),
        "<< /Type /NavNode /Dur 2 /NA << /S /Named /N /NextPage >> /Prev 4 0 R /Next 6 0 R >>"
            .to_owned(),
        "<< /Type /NavNode /NA << /S /URI /URI (https://three.example) >> /PA << /S /GoTo /D [3 0 R /Fit] >> /Prev 5 0 R >>"
            .to_owned(),
    ])
}

fn entry(
    duration: Option<f64>,
    next_action: Option<ActionDetail>,
    previous_action: Option<ActionDetail>,
) -> PresentationStepEntry {
    PresentationStepEntry {
        duration,
        next_action,
        previous_action,
    }
}

fn large_submit_form_entries(steps: usize) -> Vec<PresentationStepEntry> {
    (0..steps)
        .map(|_| {
            entry(
                None,
                Some(ActionDetail::SubmitForm {
                    file: "https://submit.example".to_owned(),
                    fields: (0..4096).map(|index| format!("field-{index}")).collect(),
                    flags: 0,
                }),
                None,
            )
        })
        .collect()
}

#[test]
fn authored_chain_actions_share_the_aggregate_budget() {
    // 16 × 4096 = 65,536 field names: exactly ACTION_AGGREGATE_MAX_ENTRIES.
    let at_cap = large_submit_form_entries(16);
    let over = large_submit_form_entries(17);
    let expected = Error::TooMany {
        what: "action entries across a bulk read",
        limit: ACTION_AGGREGATE_MAX_ENTRIES,
    };

    let mut edit = MutableDocument::new(Document::open(basic_page("")).expect("opens"));
    edit.set_presentation_steps(0, &at_cap)
        .expect("at cap sets");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.presentation_steps(0).expect("reads").len(), 16);

    let mut edit = MutableDocument::new(reopened);
    assert_eq!(
        edit.set_presentation_steps(0, &over)
            .expect_err("over cap refused"),
        expected
    );
    assert!(edit.changes().is_empty(), "refusal leaves no changes");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.presentation_steps(0).expect("reads").len(), 16);

    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_presentation_steps(0, &at_cap)
        .expect("builder at cap sets");
    assert_eq!(
        builder
            .set_presentation_steps(0, &over)
            .expect_err("builder over cap refused"),
        expected
    );
    let built = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(built.presentation_steps(0).expect("reads").len(), 16);
}

fn refusal(error: Error, expected: &str) {
    assert!(
        matches!(error, Error::Malformed { what, .. } if what == expected),
        "{error:?}"
    );
}

#[test]
fn absent_pressteps_reads_as_empty() {
    let document = Document::open(basic_page("")).expect("opens");
    assert!(document.presentation_steps(0).expect("reads").is_empty());
    let chain = document.presentation_steps_chain(0).expect("reads");
    assert_eq!(chain.first, None);
    assert!(chain.steps.is_empty());
    assert!(document.presentation_steps(1).is_err());
}

#[test]
fn linked_chain_reads_actions_durations_and_links() {
    let document = Document::open(chain_pdf()).expect("opens");
    let steps = document.presentation_steps(0).expect("reads");
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(steps[0].duration, Some(1.5));
    assert_eq!(
        steps[0].next_action,
        Some(ActionDetail::Action(Action::Uri(
            "https://one.example".to_owned()
        )))
    );
    assert_eq!(
        steps[0].previous_action,
        Some(ActionDetail::Action(Action::Named("FirstPage".to_owned())))
    );
    assert_eq!(steps[1].id, Some(ObjectId::new(5, 0)));
    assert_eq!(steps[1].duration, Some(2.0));
    assert_eq!(
        steps[1].next_action,
        Some(ActionDetail::Action(Action::Named("NextPage".to_owned())))
    );
    assert_eq!(steps[1].previous_action, None);
    assert_eq!(steps[2].id, Some(ObjectId::new(6, 0)));
    assert_eq!(steps[2].duration, None);
    assert_eq!(
        steps[2].previous_action,
        Some(ActionDetail::Action(Action::GoTo(Destination {
            page: Some(0),
            page_ref: Some(ObjectId::new(3, 0)),
            kind: DestinationKind::Fit,
        })))
    );
    let chain = document.presentation_steps_chain(0).expect("reads");
    assert_eq!(chain.first, Some(ObjectId::new(4, 0)));
    assert_eq!(chain.steps, steps);
}

#[test]
fn direct_nodes_read_without_ids() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps << /Type /NavNode /Dur 1 /Next << /Type /NavNode /Dur 2 >> >> >>".to_owned(),
    ]))
    .expect("opens");
    let chain = document.presentation_steps_chain(0).expect("reads");
    assert_eq!(chain.first, None);
    assert_eq!(chain.steps.len(), 2);
    assert_eq!(chain.steps[0].id, None);
    assert_eq!(chain.steps[0].duration, Some(1.0));
    assert_eq!(chain.steps[1].id, None);
    assert_eq!(chain.steps[1].duration, Some(2.0));
}

fn node_document(node: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps 4 0 R >>".to_owned(),
        node.to_owned(),
    ]))
    .expect("opens")
}

#[test]
fn malformed_nodes_types_actions_and_durations_are_refused() {
    let wrong_type = node_document("<< /Type /Page >>");
    refusal(
        wrong_type.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Type must be /NavNode",
    );

    let bad_duration = node_document("<< /Type /NavNode /Dur -1 >>");
    refusal(
        bad_duration.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Dur must be finite and non-negative",
    );

    let text_duration = node_document("<< /Type /NavNode /Dur (slow) >>");
    refusal(
        text_duration
            .presentation_steps(0)
            .expect_err("must refuse"),
        "a /PresSteps node /Dur must be a number",
    );

    let bad_action = node_document("<< /Type /NavNode /NA (not-a-dict) >>");
    refusal(
        bad_action.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node action must be an action dictionary",
    );

    let bad_prev = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps 4 0 R >>".to_owned(),
        "<< /Type /NavNode /Prev 5 0 R >>".to_owned(),
        "<< /Type /NavNode >>".to_owned(),
    ]))
    .expect("opens");
    refusal(
        bad_prev.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Prev does not match the previous node",
    );

    let direct_array = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps 4 0 R >>".to_owned(),
        "[1 2]".to_owned(),
    ]))
    .expect("opens");
    refusal(
        direct_array.presentation_steps(0).expect_err("must refuse"),
        "/PresSteps must be a navigation node dictionary",
    );

    let bad_next = node_document("<< /Type /NavNode /Next 5 >>");
    refusal(
        bad_next.presentation_steps(0).expect_err("must refuse"),
        "/PresSteps /Next must be a navigation node dictionary",
    );
}

#[test]
fn cycles_and_mismatched_prev_links_are_refused() {
    let cycle = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps 4 0 R >>".to_owned(),
        "<< /Type /NavNode /Next 5 0 R >>".to_owned(),
        "<< /Type /NavNode /Prev 4 0 R /Next 4 0 R >>".to_owned(),
    ]))
    .expect("opens");
    refusal(
        cycle.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps chain repeats a node",
    );

    let mismatched = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps 4 0 R >>".to_owned(),
        "<< /Type /NavNode /Next 5 0 R >>".to_owned(),
        "<< /Type /NavNode /Prev 6 0 R >>".to_owned(),
        "<< /Type /NavNode >>".to_owned(),
    ]))
    .expect("opens");
    refusal(
        mismatched.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Prev does not match the previous node",
    );
}

#[test]
fn direct_prev_links_must_match_the_preceding_node() {
    let matching = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps << /Type /NavNode /Dur 1 /Next 4 0 R >> >>".to_owned(),
        "<< /Type /NavNode /Dur 2 /Prev << /Type /NavNode /Dur 1 /Next 4 0 R >> >>".to_owned(),
    ]))
    .expect("opens");
    let steps = matching.presentation_steps(0).expect("reads");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].id, None);
    assert_eq!(steps[1].id, Some(ObjectId::new(4, 0)));

    let mismatched = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps << /Type /NavNode /Dur 1 /Next 4 0 R >> >>".to_owned(),
        "<< /Type /NavNode /Dur 2 /Prev << /Type /NavNode /Dur 1 >> >>".to_owned(),
    ]))
    .expect("opens");
    refusal(
        mismatched.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Prev does not match the previous node",
    );

    let direct_chain = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps << /Type /NavNode /Next << /Type /NavNode /Prev << /Type /NavNode /Dur 9 >> >> >> >>".to_owned(),
    ]))
    .expect("opens");
    refusal(
        direct_chain.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Prev does not match the previous node",
    );
}

#[test]
fn first_node_prev_link_is_refused() {
    let direct = node_document("<< /Type /NavNode /Prev << /Type /NavNode >> >>");
    refusal(
        direct.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Prev does not match the previous node",
    );

    let direct_first = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps << /Type /NavNode /Prev << /Type /NavNode >> >> >>".to_owned(),
    ]))
    .expect("opens");
    refusal(
        direct_first.presentation_steps(0).expect_err("must refuse"),
        "a /PresSteps node /Prev does not match the previous node",
    );
}

#[test]
fn oversized_chain_is_refused() {
    let nodes = PRESSTEPS_MAX_NODES + 1;
    let mut objects = Vec::with_capacity(nodes + 3);
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_owned());
    objects.push("<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned());
    objects
        .push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps 4 0 R >>".to_owned());
    for position in 0..nodes {
        let number = position + 4;
        let mut body = "<< /Type /NavNode".to_owned();
        if position > 0 {
            body.push_str(&format!(" /Prev {} 0 R", number - 1));
        }
        if position + 1 < nodes {
            body.push_str(&format!(" /Next {} 0 R", number + 1));
        }
        body.push_str(" >>");
        objects.push(body);
    }
    let document = Document::open(pdf(&objects)).expect("opens");
    assert_eq!(
        document.presentation_steps(0).expect_err("must refuse"),
        Error::TooMany {
            what: "a /PresSteps chain",
            limit: PRESSTEPS_MAX_NODES,
        }
    );
}
