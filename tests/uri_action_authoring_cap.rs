//! Authoring `/URI` actions must keep the written dictionary within
//! `MAX_ACTION_ENTRIES` (4096), matching what the reader accepts.

use pdf2::{Document, Error, MutableDocument, ObjectId, UriActionDetail};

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

fn link_pdf(action: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] {action} >>"),
    ])
}

#[test]
fn full_action_dictionary_is_updated_in_place_within_cap() {
    let mut entries = String::from(
        "/S /URI /URI (https://old.example) /Next << /S /URI /URI (https://next.example) >>",
    );
    for index in 0..4093 {
        entries.push_str(&format!(" /K{index} 1"));
    }
    // /S, /URI, /Next and 4093 /K entries: exactly 4096 entries.
    let pdf = link_pdf(&format!("/A << {entries} >>"));
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    edit.set_page_annotation_uri_action(
        0,
        0,
        Some(&UriActionDetail {
            uri: "https://new.example".to_owned(),
            is_map: false,
        }),
    )
    .expect("replaces /URI within the cap");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.page_annotation_uri_actions(0).expect("reads"),
        vec![Some(UriActionDetail {
            uri: "https://new.example".to_owned(),
            is_map: false,
        })]
    );
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
    let action = link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .expect("action dictionary");
    assert_eq!(action.entries().len(), 4096);
    assert!(action.get(b"Next").is_some());
    assert!(action.get(b"K0").is_some());
    assert!(action.get(b"K4092").is_some());
}

#[test]
fn full_unrelated_action_dictionary_rejects_inserting_keys() {
    let mut entries = String::from("/Next << /S /URI /URI (https://next.example) >>");
    for index in 0..4095 {
        entries.push_str(&format!(" /K{index} 1"));
    }
    // /Next and 4095 /K entries: exactly 4096 entries, no /S or /URI.
    let pdf = link_pdf(&format!("/A << {entries} >>"));
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let error = edit
        .set_page_annotation_uri_action(
            0,
            0,
            Some(&UriActionDetail {
                uri: "https://new.example".to_owned(),
                is_map: true,
            }),
        )
        .expect_err("adding /S, /URI and /IsMap would exceed the cap");
    assert!(matches!(error, Error::TooMany { .. }), "{error:?}");

    // The rejection did not mutate the document: the original action stays
    // intact and within the reader's cap.
    let saved = edit.save_incremental().expect("saves unchanged");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
    let action = link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .expect("action dictionary");
    assert_eq!(action.entries().len(), 4096);
    assert!(action.get(b"Next").is_some());
    assert!(action.get(b"K0").is_some());
    assert_eq!(
        reopened.page_annotation_uri_actions(0).expect("reads"),
        vec![None]
    );
}

#[test]
fn normal_action_authoring_preserves_unrelated_keys() {
    let pdf = link_pdf(
        "/A << /S /GoTo /D [3 0 R /Fit] /Custom 7 /Next << /S /URI /URI (https://next.example) >> >>",
    );
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    edit.set_page_annotation_uri_action(
        0,
        0,
        Some(&UriActionDetail {
            uri: "https://new.example".to_owned(),
            is_map: true,
        }),
    )
    .expect("authors URI action");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.page_annotation_uri_actions(0).expect("reads"),
        vec![Some(UriActionDetail {
            uri: "https://new.example".to_owned(),
            is_map: true,
        })]
    );
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
    let action = link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .expect("action dictionary");
    assert!(action.get(b"Custom").is_some());
    assert!(action.get(b"Next").is_some());
    assert!(action.get(b"D").is_some());
}
