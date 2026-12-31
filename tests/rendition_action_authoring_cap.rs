//! Authoring `/Rendition` actions must keep the written `/A` dictionary
//! within `MAX_ACTION_ENTRIES` (4096), matching what the reader accepts.

use pdf2::{Document, Error, MutableDocument, Object, ObjectId, RenditionAction};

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

/// A one-page document whose single `/Link` annotation `4 0 R` carries the
/// given `/A` action dictionary, alongside the rendition `5 0 R` and `/Screen`
/// annotation `6 0 R`.
fn fixture(action: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << {action} >> >>"),
        "<< /Type /Rendition /S /MR >>".to_owned(),
        "<< /Type /Annot /Subtype /Screen /Rect [0 0 100 100] >>".to_owned(),
    ])
}

fn extras(count: usize) -> String {
    let mut out = String::new();
    for index in 0..count {
        out.push_str(&format!(" /K{index} 1"));
    }
    out
}

fn saved_action(saved: &[u8]) -> Object {
    let reopened = Document::open(saved).expect("reopens");
    reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object")
        .as_dict()
        .expect("link dict")
        .get(b"A")
        .cloned()
        .expect("action dictionary")
}

#[test]
fn full_action_dictionary_refuses_rendition_insertion() {
    // /Next plus 4095 /K entries: exactly 4096 entries, no /S or /R. Adding
    // /S, /R, /AN and /OP would exceed the reader's action entry cap.
    let action = format!(
        "/Next << /S /URI /URI (https://next.example) >>{}",
        extras(4095)
    );
    let pdf = fixture(&action);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let rendition = RenditionAction {
        rendition: ObjectId::new(5, 0),
        annotation: Some(ObjectId::new(6, 0)),
        operation: Some(2),
    };
    let result = edit.set_page_annotation_rendition_action(0, 0, Some(&rendition));
    assert!(
        matches!(result, Err(Error::TooMany { limit: 4096, .. })),
        "unexpected result: {result:?}"
    );

    // The refusal happens before mutation: the 4096-entry action and /Next
    // remain intact.
    let saved = edit.save_incremental().expect("saves unchanged");
    let action = saved_action(&saved);
    let action = action.as_dict().expect("action dict");
    assert_eq!(action.entries().len(), 4096);
    assert!(action.get(b"S").is_none());
    assert!(action.get(b"R").is_none());
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());
}

#[test]
fn rendition_authoring_within_action_cap_round_trips_and_preserves_next() {
    // /Next plus 4091 /K entries: 4092 entries; adding /S, /R, /AN and /OP
    // reaches exactly 4096.
    let action = format!(
        "/Next << /S /URI /URI (https://next.example) >>{}",
        extras(4091)
    );
    let pdf = fixture(&action);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let rendition = RenditionAction {
        rendition: ObjectId::new(5, 0),
        annotation: Some(ObjectId::new(6, 0)),
        operation: Some(1),
    };
    edit.set_page_annotation_rendition_action(0, 0, Some(&rendition))
        .expect("authors within cap");
    let saved = edit.save_incremental().expect("saves");

    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_rendition_actions(0)
            .expect("reads saved action"),
        vec![Some(rendition)]
    );
    let action = saved_action(&saved);
    let action = action.as_dict().expect("action dict");
    assert_eq!(action.entries().len(), 4096);
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());
    assert!(action.get(b"K0").is_some());
    assert!(action.get(b"K4090").is_some());
}

#[test]
fn existing_rendition_entries_do_not_grow_past_cap() {
    // /S, /R, /AN, /OP and /Next plus 4091 /K entries: exactly 4096 entries.
    // Replacing the rendition entries keeps the dictionary at 4096.
    let action = format!(
        "/S /Rendition /R 5 0 R /AN 6 0 R /OP 0 /Next << /S /URI /URI (https://next.example) >>{}",
        extras(4091)
    );
    let pdf = fixture(&action);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let rendition = RenditionAction {
        rendition: ObjectId::new(5, 0),
        annotation: Some(ObjectId::new(6, 0)),
        operation: Some(4),
    };
    edit.set_page_annotation_rendition_action(0, 0, Some(&rendition))
        .expect("replaces within cap");
    let saved = edit.save_incremental().expect("saves");
    let action = saved_action(&saved);
    let action = action.as_dict().expect("action dict");
    assert_eq!(action.entries().len(), 4096);

    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_rendition_actions(0)
            .expect("reads saved action"),
        vec![Some(rendition)]
    );
    let action = saved_action(&saved);
    let action = action.as_dict().expect("action dict");
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());
}

#[test]
fn normal_rendition_authoring_preserves_unrelated_keys() {
    let pdf = fixture(
        "/S /GoTo /D [3 0 R /Fit] /Custom 7 /Next << /S /URI /URI (https://next.example) >>",
    );
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let rendition = RenditionAction {
        rendition: ObjectId::new(5, 0),
        annotation: None,
        operation: None,
    };
    edit.set_page_annotation_rendition_action(0, 0, Some(&rendition))
        .expect("authors rendition action");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_rendition_actions(0)
            .expect("reads saved action"),
        vec![Some(rendition)]
    );
    let action = saved_action(&saved);
    let action = action.as_dict().expect("action dict");
    assert!(action.get(b"Custom").is_some());
    assert!(action.get(b"Next").and_then(Object::as_dict).is_some());
    assert!(action.get(b"D").is_some());
}
