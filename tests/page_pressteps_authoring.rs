//! Page `/PresSteps` authoring tests (§12.4.4.2, Table 163).

use pdf2::{
    Action, ActionDetail, Destination, DestinationKind, Document, DocumentBuilder, Error,
    MutableDocument, ObjectId, OcgStateChange, PRESSTEPS_MAX_NODES, PresentationStepEntry, Rect,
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

fn sample_entries() -> Vec<PresentationStepEntry> {
    vec![
        entry(
            Some(1.5),
            Some(ActionDetail::Action(Action::Uri(
                "https://one.example".to_owned(),
            ))),
            Some(ActionDetail::Action(Action::Named("FirstPage".to_owned()))),
        ),
        entry(
            Some(0.0),
            Some(ActionDetail::Action(Action::Named("NextPage".to_owned()))),
            None,
        ),
        entry(
            None,
            None,
            Some(ActionDetail::Action(Action::Uri(
                "https://back.example".to_owned(),
            ))),
        ),
    ]
}

#[test]
fn authoring_round_trips_actions_durations_links_and_clears() {
    let entries = sample_entries();
    let mut edit = MutableDocument::new(Document::open(basic_page("")).expect("opens"));
    edit.set_presentation_steps(0, &entries).expect("sets");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let steps = reopened.presentation_steps(0).expect("reads");
    assert_eq!(steps.len(), entries.len());
    for (step, expected) in steps.iter().zip(&entries) {
        assert_eq!(step.duration, expected.duration);
        assert_eq!(step.next_action, expected.next_action);
        assert_eq!(step.previous_action, expected.previous_action);
        assert!(step.id.is_some());
    }
    assert_ne!(steps[0].id, steps[1].id);
    assert_ne!(steps[1].id, steps[2].id);

    let mut edit = MutableDocument::new(reopened);
    edit.clear_presentation_steps(0).expect("clears");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(reopened.presentation_steps(0).expect("reads").is_empty());
}

#[test]
fn authoring_preserves_page_keys_and_refuses_atomically() {
    let base = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Tabs /R /Dur 5 >>".to_owned(),
    ]))
    .expect("opens");
    let entries = sample_entries();
    let mut edit = MutableDocument::new(base);
    edit.set_presentation_steps(0, &entries).expect("sets");
    assert_eq!(edit.changes().len(), entries.len() + 1);
    let saved = edit.save_incremental().expect("saves");

    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.page_tab_order(0).expect("tabs"), Some("R".into()));
    assert_eq!(reopened.page_duration(0).expect("duration"), Some(5.0));

    let mut edit = MutableDocument::new(reopened);
    let invalid_duration = [entry(Some(-1.0), None, None)];
    let non_finite = [entry(Some(f64::NAN), None, None)];
    let unsupported = [entry(
        None,
        Some(ActionDetail::Action(Action::Other("other"))),
        None,
    )];
    let bad_destination = [entry(
        None,
        Some(ActionDetail::Action(Action::GoTo(Destination {
            page: Some(9),
            page_ref: None,
            kind: DestinationKind::Fit,
        }))),
        None,
    )];
    let oversized = vec![PresentationStepEntry::default(); PRESSTEPS_MAX_NODES + 1];
    for invalid in [
        &invalid_duration[..],
        &non_finite,
        &unsupported,
        &bad_destination,
        &oversized,
    ] {
        assert!(edit.set_presentation_steps(0, invalid).is_err());
    }
    assert!(
        edit.set_presentation_steps(9, &entries).is_err(),
        "out-of-range page"
    );
    assert!(edit.changes().is_empty(), "refusals leave no changes");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let steps = reopened.presentation_steps(0).expect("reads");
    assert_eq!(steps.len(), entries.len());
    for (step, expected) in steps.iter().zip(&entries) {
        assert_eq!(step.duration, expected.duration);
        assert_eq!(step.next_action, expected.next_action);
        assert_eq!(step.previous_action, expected.previous_action);
    }
    assert_eq!(reopened.page_tab_order(0).expect("tabs"), Some("R".into()));
    assert_eq!(reopened.page_duration(0).expect("duration"), Some(5.0));
}

#[test]
fn builder_authoring_round_trips_refuses_and_clears() {
    let entries = sample_entries();
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_presentation_steps(0, &entries)
        .expect("builder sets");
    assert!(builder.set_presentation_steps(4, &entries).is_err());
    assert!(
        builder
            .set_presentation_steps(0, &[entry(Some(f64::INFINITY), None, None)])
            .is_err()
    );
    assert!(
        builder
            .set_presentation_steps(
                0,
                &[entry(
                    None,
                    Some(ActionDetail::Action(Action::Other("other"))),
                    None
                )]
            )
            .is_err()
    );
    let built = Document::open(builder.save().expect("saves")).expect("opens");
    let steps = built.presentation_steps(0).expect("reads");
    assert_eq!(steps.len(), entries.len());
    for (step, expected) in steps.iter().zip(&entries) {
        assert_eq!(step.duration, expected.duration);
        assert_eq!(step.next_action, expected.next_action);
        assert_eq!(step.previous_action, expected.previous_action);
    }

    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_presentation_steps(0, &entries)
        .expect("builder sets");
    builder.clear_presentation_steps(0).expect("builder clears");
    let built = Document::open(builder.save().expect("saves")).expect("opens");
    assert!(built.presentation_steps(0).expect("reads").is_empty());
}

#[test]
fn builder_pressteps_refuse_undeclared_ocg_groups_before_mutation() {
    let entries = sample_entries();
    let action = ActionDetail::SetOcgState {
        changes: vec![OcgStateChange::On(ObjectId::new(5, 0))],
        preserve_radio_buttons: true,
    };
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_presentation_steps(0, &entries)
        .expect("builder sets");
    let error = builder
        .set_presentation_steps(0, &[entry(None, Some(action.clone()), None)])
        .expect_err("next action refuses undeclared group");
    assert!(
        matches!(error, Error::Form { ref message } if message == "a /SetOCGState action names an undeclared optional content group"),
        "{error:?}"
    );
    let error = builder
        .set_presentation_steps(0, &[entry(None, None, Some(action))])
        .expect_err("previous action refuses undeclared group");
    assert!(
        matches!(error, Error::Form { ref message } if message == "a /SetOCGState action names an undeclared optional content group"),
        "{error:?}"
    );
    let built = Document::open(builder.save().expect("saves")).expect("opens");
    let steps = built.presentation_steps(0).expect("reads");
    assert_eq!(steps.len(), entries.len());
    for (step, expected) in steps.iter().zip(&entries) {
        assert_eq!(step.duration, expected.duration);
        assert_eq!(step.next_action, expected.next_action);
        assert_eq!(step.previous_action, expected.previous_action);
    }
}
