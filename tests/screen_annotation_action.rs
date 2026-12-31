//! Library tests for `/Screen` annotation `/A` action reading and authoring
//! (§12.5.6.17, Table 190).

use pdf2::{Action, ActionDetail, Document, Error, MutableDocument, Object, ObjectId, Rect};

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

fn action_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Screen /Rect [10 20 110 90] \
         /A << /S /URI /URI (https://screen.example) >> >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [120 120 140 140] \
         /A << /S /URI /URI (https://text.example) >> >>"
            .into(),
        "<< /Type /Annot /Subtype /Screen /Rect [150 150 250 220] >>".into(),
        "<< /Type /Annot /Subtype /Screen /Rect [10 10 40 40] /A null >>".into(),
        "<< /Type /Annot /Subtype /Screen /Rect [60 60 90 90] /A 9 0 R >>".into(),
        "<< /S /SubmitForm /F (https://form.example/submit) \
         /Fields [(Field)] /Flags 3 >>"
            .into(),
    ])
}

fn edit_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] \
         /A << /S /URI /URI (https://keep.example) >> /NM (text) >>"
            .into(),
        "<< /Type /Annot /Subtype /Screen /Rect [0 0 50 50] /T (Old) \
         /NM (keep-screen) /Custom 7 \
         /A << /S /URI /URI (https://old.example) >> >>"
            .into(),
        "<< /Type /Annot /Subtype /Screen /Rect [50 50 100 100] \
         /T (Second) /F 4 >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [100 100 120 120] \
         /A << /S /URI /URI (https://trailing.example) >> >>"
            .into(),
    ])
}

fn uri(text: &str) -> ActionDetail {
    ActionDetail::Action(Action::Uri(text.to_owned()))
}

#[test]
fn reads_screen_actions_aligned_with_screen_annotations() {
    let doc = Document::open(action_fixture()).expect("opens");
    let screens = doc.screen_annotations(0).expect("screens");
    let actions = doc
        .page_screen_annotation_actions(0)
        .expect("screen actions");
    assert_eq!(actions.len(), screens.len());
    assert_eq!(
        actions,
        vec![
            Some(uri("https://screen.example")),
            None,
            None,
            Some(ActionDetail::SubmitForm {
                file: "https://form.example/submit".to_owned(),
                fields: vec!["Field".to_owned()],
                flags: 3,
            }),
        ]
    );
}

#[test]
fn screen_action_set_and_clear_round_trip_preserving_keys() {
    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("opens"));
    let submitted = ActionDetail::SubmitForm {
        file: "https://new.example/submit".to_owned(),
        fields: vec!["Name".to_owned()],
        flags: 1,
    };
    // `screen_index` counts /Screen annotations, skipping the leading /Text.
    edit.set_screen_annotation_action(0, 1, Some(&submitted))
        .expect("set second Screen action");
    edit.set_screen_annotation_action(0, 0, Some(&uri("https://new.example")))
        .expect("replace first Screen action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_screen_annotation_actions(0)
            .expect("read actions"),
        vec![Some(uri("https://new.example")), Some(submitted.clone()),]
    );
    assert_eq!(reopened.screen_annotations(0).expect("screens").len(), 2);

    let first = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("first Screen object")
        .as_dict()
        .cloned()
        .expect("first Screen dict");
    assert_eq!(first.get(b"T"), Some(&Object::string("Old")));
    assert_eq!(first.get(b"NM"), Some(&Object::string("keep-screen")));
    assert_eq!(first.get(b"Custom"), Some(&Object::Integer(7)));
    assert!(first.get(b"A").and_then(Object::as_dict).is_some());

    let second = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("second Screen object")
        .as_dict()
        .cloned()
        .expect("second Screen dict");
    assert_eq!(second.get(b"T"), Some(&Object::string("Second")));
    assert_eq!(second.get(b"F"), Some(&Object::Integer(4)));

    let text = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("text object")
        .as_dict()
        .cloned()
        .expect("text dict");
    let text_action = text
        .get(b"A")
        .and_then(Object::as_dict)
        .expect("text action dictionary");
    assert_eq!(
        text_action.get(b"S").and_then(Object::as_name),
        Some(&b"URI"[..])
    );
    assert_eq!(
        text_action
            .get(b"URI")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("https://keep.example".to_owned()),
        "unrelated annotation actions are untouched"
    );

    let mut edit = MutableDocument::new(reopened);
    edit.clear_screen_annotation_action(0, 0)
        .expect("clear first Screen action");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    assert_eq!(
        reopened
            .page_screen_annotation_actions(0)
            .expect("read cleared"),
        vec![None, Some(submitted.clone())]
    );
    let first = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("first Screen object")
        .as_dict()
        .cloned()
        .expect("first Screen dict");
    assert!(!first.contains_key(b"A"));
    assert_eq!(first.get(b"Custom"), Some(&Object::Integer(7)));

    let mut edit = MutableDocument::new(reopened);
    edit.set_screen_annotation_action(0, 1, None)
        .expect("set None clears second Screen action");
    let saved = edit.save_incremental().expect("save second clear");
    let reopened = Document::open(&saved[..]).expect("reopen second clear");
    assert_eq!(
        reopened
            .page_screen_annotation_actions(0)
            .expect("read all cleared"),
        vec![None, None]
    );
    let second = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("second Screen object")
        .as_dict()
        .cloned()
        .expect("second Screen dict");
    assert_eq!(second.get(b"T"), Some(&Object::string("Second")));
    assert_eq!(second.get(b"F"), Some(&Object::Integer(4)));
}

#[test]
fn screen_action_refusals_leave_overlay_unchanged() {
    let mut edit = MutableDocument::new(Document::open(edit_fixture()).expect("opens"));
    let before_changes = edit.changes().len();
    let before_next = edit.next_object();
    let good = uri("https://refused.example");

    assert!(
        edit.set_screen_annotation_action(0, 2, Some(&good))
            .is_err()
    );
    assert!(edit.clear_screen_annotation_action(0, 2).is_err());
    assert!(
        edit.set_screen_annotation_action(9, 0, Some(&good))
            .is_err()
    );
    assert!(edit.clear_screen_annotation_action(9, 0).is_err());
    assert!(
        edit.set_screen_annotation_action(
            0,
            0,
            Some(&ActionDetail::Action(Action::Other("other"))),
        )
        .is_err()
    );
    assert!(
        edit.set_screen_annotation_action(
            0,
            0,
            Some(&ActionDetail::SubmitForm {
                file: "https://bad.example".to_owned(),
                fields: Vec::new(),
                flags: 1 << 12,
            }),
        )
        .is_err()
    );
    assert!(
        edit.set_screen_annotation_action(
            0,
            0,
            Some(&ActionDetail::ResetForm {
                fields: vec!["F".repeat(4097)],
                flags: 0,
            }),
        )
        .is_err()
    );
    assert_eq!(edit.changes().len(), before_changes);
    assert_eq!(edit.next_object(), before_next);

    let saved = edit.save_incremental().expect("save unchanged");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_screen_annotation_actions(0)
            .expect("unchanged actions"),
        vec![Some(uri("https://old.example")), None]
    );

    let mut edit = MutableDocument::new(reopened);
    let before_changes = edit.changes().len();
    assert!(
        edit.set_screen_annotation_action(0, 2, Some(&good))
            .is_err()
    );
    assert!(edit.clear_screen_annotation_action(0, 2).is_err());
    assert_eq!(edit.changes().len(), before_changes);

    let highlight_only = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 50] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(highlight_only).expect("opens"));
    assert!(
        edit.set_screen_annotation_action(0, 0, Some(&good))
            .is_err()
    );
    assert!(edit.clear_screen_annotation_action(0, 0).is_err());
    assert!(edit.changes().is_empty());
}

fn action_entries(extra: usize) -> String {
    let mut out = String::new();
    for index in 0..extra {
        out.push_str(&format!(" /K{index} 1"));
    }
    out
}

#[test]
fn screen_action_read_caps_and_rejects_non_dictionary_actions() {
    let at_cap = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        format!(
            "<< /Type /Annot /Subtype /Screen /Rect [0 0 10 10] \
             /A << /S /URI /URI (https://x.example){} >> >>",
            action_entries(4094)
        ),
    ]);
    let doc = Document::open(at_cap).expect("opens");
    assert_eq!(
        doc.page_screen_annotation_actions(0).expect("at cap"),
        vec![Some(uri("https://x.example"))]
    );

    let over_cap = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        format!(
            "<< /Type /Annot /Subtype /Screen /Rect [0 0 10 10] \
             /A << /S /URI /URI (https://x.example){} >> >>",
            action_entries(4095)
        ),
    ]);
    let doc = Document::open(over_cap).expect("opens");
    assert!(matches!(
        doc.page_screen_annotation_actions(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    for bad in ["5", "[1]", "(not a dictionary)"] {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
            format!("<< /Type /Annot /Subtype /Screen /Rect [0 0 10 10] /A {bad} >>"),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            matches!(
                doc.page_screen_annotation_actions(0),
                Err(Error::Malformed { .. })
            ),
            "action {bad} must be refused"
        );
    }
}

#[test]
fn authored_screen_annotation_accepts_action_and_reads_it_back() {
    let blank = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(blank).expect("opens"));
    edit.add_screen_annotation(
        0,
        Rect::new(10.0, 20.0, 110.0, 90.0),
        Some("Presenter"),
        Some("Ready"),
    )
    .expect("add screen");
    edit.set_screen_annotation_action(0, 0, Some(&uri("https://present.example")))
        .expect("set action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_screen_annotation_actions(0)
            .expect("read action"),
        vec![Some(uri("https://present.example"))]
    );
    let screens = reopened.screen_annotations(0).expect("screens");
    assert_eq!(screens[0].title.as_deref(), Some("Presenter"));
    assert_eq!(screens[0].contents.as_deref(), Some("Ready"));
}
