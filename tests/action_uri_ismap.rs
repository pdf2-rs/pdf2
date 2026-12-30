//! Reading and authoring `/URI` actions with `/IsMap` (§12.6.4.8 Table 210).

use pdf2::{
    Action, ActionDetail, Document, Error, MutableDocument, Object, ObjectId, PdfString,
    UriActionDetail,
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

// Objects: 1 catalog, 2 pages, 3 page, 4 URI link with /IsMap true, /Next and
// /Custom, 5 URI link with /IsMap false, 6 URI link without /IsMap, 7 GoTo
// link, 8 non-link annotation, 9 indirect URI action with /IsMap true, 10 link
// referencing it.
fn read_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 10 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (keep) /A << /S /URI /URI (https://map.example/?x=1) /IsMap true /Next << /S /URI /URI (https://next.example) >> /Custom 7 >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /A << /S /URI /URI (https://false.example) /IsMap false >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 0 30 10] /A << /S /URI /URI (https://absent.example) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [30 0 40 10] /A << /S /GoTo /D [3 0 R /Fit] >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [40 0 50 10] >>".to_owned(),
        "<< /S /URI /URI (https://indirect.example) /IsMap true >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [50 0 60 10] /A 9 0 R >>".to_owned(),
    ])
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
fn reads_is_map_true_false_absent_and_indirect() {
    let document = Document::open(read_fixture()).expect("opens");
    let actions = document
        .page_annotation_uri_actions(0)
        .expect("reads URI actions");
    assert_eq!(
        actions,
        vec![
            Some(UriActionDetail {
                uri: "https://map.example/?x=1".to_owned(),
                is_map: true,
            }),
            Some(UriActionDetail {
                uri: "https://false.example".to_owned(),
                is_map: false,
            }),
            Some(UriActionDetail {
                uri: "https://absent.example".to_owned(),
                is_map: false,
            }),
            None,
            None,
            Some(UriActionDetail {
                uri: "https://indirect.example".to_owned(),
                is_map: true,
            }),
        ]
    );

    // The existing detailed reader keeps its shape and ignores `/IsMap`.
    let page = document.page(0).expect("page");
    let detailed = document
        .link_actions_detail_on(&page)
        .expect("reads detailed links");
    assert!(
        matches!(
            detailed.first().map(|link| &link.action),
            Some(ActionDetail::Action(Action::Uri(uri))) if uri == "https://map.example/?x=1"
        ),
        "{detailed:?}"
    );
}

#[test]
fn malformed_uri_actions_are_refused() {
    let long = "x".repeat(4097);
    for action in [
        "/A << /S /URI >>".to_owned(),
        "/A << /S /URI /URI /Name >>".to_owned(),
        "/A << /S /URI /URI () >>".to_owned(),
        "/A << /S /URI /URI (https://bad\\n.example) >>".to_owned(),
        "/A << /S /URI /URI (https://bad.example) /IsMap /Yes >>".to_owned(),
        "/A << /S /URI /URI (https://bad.example) /IsMap 1 >>".to_owned(),
        "/A << /S /URI /URI (https://bad.example) /IsMap (true) >>".to_owned(),
        "/A << /S /URI /URI (https://bad.example) /IsMap [true] >>".to_owned(),
        "/A << /S /URI /URI (https://bad.example) /IsMap null >>".to_owned(),
    ] {
        let pdf = link_pdf(&action);
        let document = Document::open(&pdf[..]).expect("opens");
        let error = document
            .page_annotation_uri_actions(0)
            .expect_err("malformed /URI action");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{action}: {error:?}"
        );
    }

    let pdf = link_pdf(&format!("/A << /S /URI /URI ({long}) >>"));
    let document = Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_uri_actions(0),
        Err(Error::TooMany { .. })
    ));

    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let pdf = link_pdf(&format!(
        "/A << /S /URI /URI (https://large.example){extras} >>"
    ));
    let document = Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_uri_actions(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn authors_uri_ismap_and_preserves_other_keys() {
    let fixture = read_fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    edit.set_page_annotation_uri_action(
        0,
        0,
        Some(&UriActionDetail {
            uri: "https://updated.example".to_owned(),
            is_map: false,
        }),
    )
    .expect("updates existing URI action");
    edit.set_page_annotation_uri_action(
        0,
        1,
        Some(&UriActionDetail {
            uri: "https://map.example/?y=2".to_owned(),
            is_map: true,
        }),
    )
    .expect("sets IsMap true");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_uri_actions(0)
        .expect("reads saved URI actions");
    assert_eq!(
        actions[0],
        Some(UriActionDetail {
            uri: "https://updated.example".to_owned(),
            is_map: false,
        })
    );
    assert_eq!(
        actions[1],
        Some(UriActionDetail {
            uri: "https://map.example/?y=2".to_owned(),
            is_map: true,
        })
    );

    // The existing action's unrelated /Next and /Custom keys survive, the
    // obsolete /IsMap is removed, and the annotation's /Contents is preserved.
    let link = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object");
    let dict = link.as_dict().expect("link dictionary");
    assert_eq!(
        dict.get(b"Contents")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("keep".to_owned())
    );
    let action = dict
        .get(b"A")
        .and_then(|value| value.as_dict())
        .expect("action dictionary");
    assert!(action.get(b"IsMap").is_none());
    assert_eq!(
        action.get(b"Custom").and_then(|value| value.as_integer()),
        Some(7)
    );
    assert!(
        action
            .get(b"Next")
            .and_then(|value| value.as_dict())
            .is_some()
    );

    // Replacing the action on the second link preserved its annotation keys.
    let second = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("second link");
    let second_action = second
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .expect("second action");
    assert!(matches!(
        second_action.get(b"IsMap"),
        Some(Object::Boolean(true))
    ));

    // Clearing removes /A and keeps the annotation.
    let mut clear = MutableDocument::new(reopened);
    clear
        .set_page_annotation_uri_action(0, 1, None)
        .expect("clears URI action");
    let saved = clear.save_incremental().expect("saves cleared");
    let reopened = Document::open(&saved[..]).expect("reopens cleared");
    let actions = reopened
        .page_annotation_uri_actions(0)
        .expect("reads cleared URI actions");
    assert_eq!(actions[1], None);
    let second = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("second link after clear");
    let dict = second.as_dict().expect("link dictionary");
    assert!(dict.get(b"A").is_none());
    assert!(dict.get(b"Rect").is_some());
}

#[test]
fn authoring_refuses_bad_values_before_mutating() {
    let fixture = read_fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    for uri in [
        String::new(),
        "https://bad.example/\u{0001}".to_owned(),
        "x".repeat(4097),
    ] {
        assert!(matches!(
            edit.set_page_annotation_uri_action(0, 1, Some(&UriActionDetail { uri, is_map: true })),
            Err(Error::Malformed { .. } | Error::TooMany { .. })
        ));
    }
    let good = UriActionDetail {
        uri: "https://good.example".to_owned(),
        is_map: true,
    };
    assert!(
        edit.set_page_annotation_uri_action(0, 4, Some(&good))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_uri_action(0, 99, Some(&good))
            .is_err()
    );
    // Refusals left the first URI action's original value intact.
    let saved = edit.save_incremental().expect("saves unchanged");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.page_annotation_uri_actions(0).expect("reads")[1],
        Some(UriActionDetail {
            uri: "https://false.example".to_owned(),
            is_map: false,
        })
    );
    // Authoring did not add `/IsMap` to non-URI actions or links without one.
    let first_link = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("first link");
    let first = first_link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .expect("first action");
    assert!(matches!(first.get(b"IsMap"), Some(Object::Boolean(true))));
}
