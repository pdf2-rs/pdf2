//! Action entry cap when authoring a `/Trans` transition action.

use pdf2::{Document, Error, MutableDocument, Object, ObjectId, TransitionAction};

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

fn fixture(action: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
    ])
}

fn action_with_entries(extra: usize, prefix: &str) -> String {
    let mut action = String::new();
    for index in 0..extra {
        action.push_str(&format!(" /{prefix}{index} 1"));
    }
    action
}

fn saved_action_entries(saved: &[u8]) -> usize {
    let reopened = Document::open(saved).expect("reopens");
    reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object")
        .as_dict()
        .expect("link dict")
        .get(b"A")
        .and_then(Object::as_dict)
        .expect("action dict")
        .entries()
        .len()
}

#[test]
fn full_action_dictionary_refuses_transition_insertion() {
    // 4096 entries including /Next, with no /S or /Trans: adding both would
    // exceed the reader's action entry cap.
    let action = format!(
        "<< /Next << /S /URI /URI (https://next.example) >>{} >>",
        action_with_entries(4095, "K")
    );
    let bytes = fixture(&action);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    let transition = TransitionAction {
        style: Some("Split".to_owned()),
        ..TransitionAction::default()
    };
    let result = edit.set_page_annotation_transition_action(0, 0, Some(&transition));
    assert!(
        matches!(result, Err(Error::TooMany { limit: 4096, .. })),
        "unexpected result: {result:?}"
    );

    let saved = edit.save_incremental().expect("saves unchanged");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let link = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object");
    let action = link
        .as_dict()
        .expect("link dict")
        .get(b"A")
        .and_then(Object::as_dict)
        .expect("action dict");
    assert_eq!(action.entries().len(), 4096);
    assert!(action.get(b"S").is_none());
    assert!(action.get(b"Trans").is_none());
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());
}

#[test]
fn transition_authoring_within_action_cap_round_trips_and_preserves_next() {
    // 4094 entries including /Next; adding /S and /Trans reaches exactly 4096.
    let action = format!(
        "<< /Next << /S /URI /URI (https://next.example) >>{} >>",
        action_with_entries(4093, "K")
    );
    let bytes = fixture(&action);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    let transition = TransitionAction {
        style: Some("Dissolve".to_owned()),
        duration: Some(1.5),
        ..TransitionAction::default()
    };
    edit.set_page_annotation_transition_action(0, 0, Some(&transition))
        .expect("authors within cap");
    let saved = edit.save_incremental().expect("saves");
    assert_eq!(saved_action_entries(&saved), 4096);

    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_transition_actions(0)
            .expect("reads saved action"),
        vec![Some(transition)]
    );
    let link = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object");
    let action = link
        .as_dict()
        .expect("link dict")
        .get(b"A")
        .and_then(Object::as_dict)
        .expect("action dict");
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());
}

#[test]
fn existing_transition_entries_do_not_grow_past_cap() {
    // 4096 entries including /S, /Trans and /Next; replacing keeps 4096.
    let action = format!(
        "<< /S /Trans /Trans << /S /Fade >> /Next << /S /URI /URI (https://next.example) >>{} >>",
        action_with_entries(4093, "K")
    );
    let bytes = fixture(&action);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    let transition = TransitionAction {
        style: Some("Wipe".to_owned()),
        duration: Some(0.0),
        direction: Some("90".to_owned()),
        ..TransitionAction::default()
    };
    edit.set_page_annotation_transition_action(0, 0, Some(&transition))
        .expect("replaces within cap");
    let saved = edit.save_incremental().expect("saves");
    assert_eq!(saved_action_entries(&saved), 4096);
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_transition_actions(0)
            .expect("reads saved action"),
        vec![Some(transition)]
    );
}

#[test]
fn normal_transition_authoring_preserves_next() {
    let bytes = fixture("<< /Next << /S /URI /URI (https://next.example) >> >>");
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    let transition = TransitionAction {
        style: Some("Fly".to_owned()),
        motion: Some("I".to_owned()),
        ..TransitionAction::default()
    };
    edit.set_page_annotation_transition_action(0, 0, Some(&transition))
        .expect("authors small action");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_transition_actions(0)
            .expect("reads saved action"),
        vec![Some(transition)]
    );
    let link = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object");
    let action = link
        .as_dict()
        .expect("link dict")
        .get(b"A")
        .and_then(Object::as_dict)
        .expect("action dict");
    assert_eq!(action.entries().len(), 3);
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());
}
