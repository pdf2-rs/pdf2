//! Reading and authoring `/Trans` transition actions (§12.6.4.15, Table 219).

use pdf2::{Error, MutableDocument, Object, TransitionAction};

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

fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (keep) /A << /S /Trans /Trans << /S /Split /D 1.5 /Dm /V /M /O /Di 270 >> /Next << /S /URI /URI (https://next.example) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /A << /S /Trans /Trans << >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 0 30 10] /A << /S /URI /URI (https://old.example) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [30 0 40 10] >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [40 0 50 10] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [50 0 60 10] /A << /S /Trans /Trans << /S /Wipe /D 0 /Di 90 >> >> >>".to_owned(),
    ])
}

#[test]
fn reads_transition_actions_aligned_to_annots() {
    let bytes = fixture();
    let document = pdf2::Document::open(&bytes[..]).expect("opens");
    let actions = document
        .page_annotation_transition_actions(0)
        .expect("transition actions");
    assert_eq!(actions.len(), 6);
    assert_eq!(
        actions[0],
        Some(TransitionAction {
            style: Some("Split".to_owned()),
            duration: Some(1.5),
            dimension: Some("V".to_owned()),
            motion: Some("O".to_owned()),
            direction: Some("270".to_owned()),
        })
    );
    assert_eq!(actions[1], Some(TransitionAction::default()));
    assert_eq!(actions[2], None);
    assert_eq!(actions[3], None);
    assert_eq!(actions[4], None);
    assert_eq!(
        actions[5],
        Some(TransitionAction {
            style: Some("Wipe".to_owned()),
            duration: Some(0.0),
            dimension: None,
            motion: None,
            direction: Some("90".to_owned()),
        })
    );
}

#[test]
fn authors_replaces_and_clears_transition_action_round_trip() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(pdf2::Document::open(&fixture[..]).expect("opens"));
    let fly = TransitionAction {
        style: Some("Fly".to_owned()),
        duration: Some(2.25),
        dimension: None,
        motion: Some("I".to_owned()),
        direction: Some("315".to_owned()),
    };
    edit.set_page_annotation_transition_action(0, 0, Some(&fly))
        .expect("replaces existing transition action");
    edit.set_page_annotation_transition_action(
        0,
        2,
        Some(&TransitionAction {
            style: Some("Dissolve".to_owned()),
            duration: None,
            dimension: None,
            motion: None,
            direction: None,
        }),
    )
    .expect("replaces URI action");
    edit.set_page_annotation_transition_action(0, 3, Some(&TransitionAction::default()))
        .expect("sets default transition action");
    let saved = edit.save_incremental().expect("saves");

    let reopened = pdf2::Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_transition_actions(0)
        .expect("reads saved actions");
    assert_eq!(actions[0], Some(fly.clone()));
    assert_eq!(actions[1], Some(TransitionAction::default()));
    assert_eq!(
        actions[2],
        Some(TransitionAction {
            style: Some("Dissolve".to_owned()),
            duration: None,
            dimension: None,
            motion: None,
            direction: None,
        })
    );
    assert_eq!(actions[3], Some(TransitionAction::default()));
    assert_eq!(actions[4], None);
    assert_eq!(
        actions[5],
        Some(TransitionAction {
            style: Some("Wipe".to_owned()),
            duration: Some(0.0),
            dimension: None,
            motion: None,
            direction: Some("90".to_owned()),
        })
    );

    // Unrelated annotation and action keys are preserved.
    let link = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("link object");
    let dict = link.as_dict().expect("link dict");
    assert_eq!(
        dict.get(b"Contents")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".to_owned())
    );
    let action = dict
        .get(b"A")
        .and_then(Object::as_dict)
        .expect("action dict");
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());

    // Clearing only removes the transition action dictionary entries.
    let mut clear = MutableDocument::new(reopened);
    clear
        .set_page_annotation_transition_action(0, 0, None)
        .expect("clears transition action");
    clear
        .set_page_annotation_transition_action(0, 2, None)
        .expect("clears replaced transition action");
    let saved = clear.save_incremental().expect("saves cleared");
    let reopened = pdf2::Document::open(&saved[..]).expect("reopens cleared");
    let actions = reopened
        .page_annotation_transition_actions(0)
        .expect("reads cleared actions");
    assert_eq!(actions[0], None);
    assert_eq!(actions[2], None);
    assert_eq!(actions[3], Some(TransitionAction::default()));
    let link = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("cleared link");
    let dict = link.as_dict().expect("cleared link dict");
    let action = dict.get(b"A").and_then(Object::as_dict).expect("next kept");
    assert!(action.get(b"S").is_none());
    assert!(action.get(b"Trans").is_none());
    assert!(action.get(b"Next").is_some());
    assert!(dict.get(b"Contents").is_some());
}

#[test]
fn refuses_missing_malformed_and_limited_transition_actions() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>";
    let bad_actions = [
        "<< /S /Trans >>",
        "<< /S /Trans /Trans 42 >>",
        "<< /S /Trans /Trans null >>",
        "<< /S /Trans /Trans << /S /Bogus >> >>",
        "<< /S /Trans /Trans << /S (bad) >> >>",
        "<< /S /Trans /Trans << /D -1 >> >>",
        "<< /S /Trans /Trans << /D (slow) >> >>",
        "<< /S /Trans /Trans << /Dm /X >> >>",
        "<< /S /Trans /Trans << /Dm 1 >> >>",
        "<< /S /Trans /Trans << /M /Q >> >>",
        "<< /S /Trans /Trans << /M 1 >> >>",
        "<< /S /Trans /Trans << /Di 45 >> >>",
        "<< /S /Trans /Trans << /Di /Wrong >> >>",
        "<< /S /Trans /Trans << /Type /Page >> >>",
        "<< /S /Trans /Trans << /SS (bad) >> >>",
        "<< /S /Trans /Trans << /B 1 >> >>",
    ];
    for action in bad_actions {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            page.to_owned(),
            format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
        ]);
        let document = pdf2::Document::open(&pdf[..]).expect("opens");
        let result = document.page_annotation_transition_actions(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "action `{action}` returned {result:?}"
        );
    }

    // Entry caps on the action and transition dictionaries.
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    for action in [
        format!("<< /S /Trans /Trans << /S /Split >>{extras} >>"),
        format!("<< /S /Trans /Trans << /S /Split{extras} >> >>"),
    ] {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            page.to_owned(),
            format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
        ]);
        let document = pdf2::Document::open(&pdf[..]).expect("opens");
        assert!(matches!(
            document.page_annotation_transition_actions(0),
            Err(Error::TooMany { .. })
        ));
    }
}

#[test]
fn accepts_name_none_direction_and_valid_optional_entries() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Trans /Trans << /S /Fly /D 3 /M /O /Di /None /Type /Trans /SS 0.5 /B true >> >> >>".to_owned(),
    ]);
    let document = pdf2::Document::open(&pdf[..]).expect("opens");
    let actions = document
        .page_annotation_transition_actions(0)
        .expect("reads");
    assert_eq!(
        actions[0],
        Some(TransitionAction {
            style: Some("Fly".to_owned()),
            duration: Some(3.0),
            dimension: None,
            motion: Some("O".to_owned()),
            direction: Some("None".to_owned()),
        })
    );
}

#[test]
fn authoring_refuses_bad_inputs_before_mutating() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(pdf2::Document::open(&fixture[..]).expect("opens"));
    let bad_actions = [
        TransitionAction {
            style: Some("Bogus".to_owned()),
            ..TransitionAction::default()
        },
        TransitionAction {
            duration: Some(-1.0),
            ..TransitionAction::default()
        },
        TransitionAction {
            duration: Some(f64::NAN),
            ..TransitionAction::default()
        },
        TransitionAction {
            duration: Some(f64::INFINITY),
            ..TransitionAction::default()
        },
        TransitionAction {
            dimension: Some("X".to_owned()),
            ..TransitionAction::default()
        },
        TransitionAction {
            motion: Some("Q".to_owned()),
            ..TransitionAction::default()
        },
        TransitionAction {
            direction: Some("45".to_owned()),
            ..TransitionAction::default()
        },
        TransitionAction {
            direction: Some("Left".to_owned()),
            ..TransitionAction::default()
        },
    ];
    for action in &bad_actions {
        assert!(
            edit.set_page_annotation_transition_action(0, 3, Some(action))
                .is_err()
        );
    }
    let good = TransitionAction {
        style: Some("Fade".to_owned()),
        ..TransitionAction::default()
    };
    // Annotation 4 is a /Text and annotation 9 is out of range.
    assert!(
        edit.set_page_annotation_transition_action(0, 4, Some(&good))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_transition_action(0, 9, Some(&good))
            .is_err()
    );
    let saved = edit.save_incremental().expect("saves unchanged");
    let reopened = pdf2::Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_transition_actions(0)
            .expect("reads"),
        fixture_actions()
    );
}

fn fixture_actions() -> Vec<Option<TransitionAction>> {
    let bytes = fixture();
    pdf2::Document::open(&bytes[..])
        .expect("opens")
        .page_annotation_transition_actions(0)
        .expect("reads")
}
