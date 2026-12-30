//! Reading and authoring `/Launch` action `/NewWindow` details (§12.6.4.6,
//! Table 207).

use pdf2::{Document, Error, LaunchActionDetail, MutableDocument, Object, ObjectId, PdfString};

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

// Objects: 1 catalog with a launch open action, 2 pages, 3 page, 4 link with
// NewWindow true and a deprecated /Win entry, 5 link with NewWindow false and
// a file-spec dictionary, 6 link with NewWindow absent, 7 link with a URI
// action, 8 link without an action, 9 non-annotation dictionary.
fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Launch /F (open.pdf) /NewWindow true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (keep) /A << /S /Launch /F (app.exe) /NewWindow true /Win << /F (legacy.exe) >> /Next << /S /URI /URI (https://next.example) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /F << /Type /Filespec /F (ignored.exe) /UF (preferred.exe) >> /NewWindow false >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /F (plain.pdf) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://old.example) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>".to_owned(),
        "<< /NotAnAnnotation true >>".to_owned(),
    ])
}

#[test]
fn reads_new_window_and_file_specifications() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    let actions = doc
        .page_annotation_launch_actions(0)
        .expect("reads launch actions");
    assert_eq!(actions.len(), 6);
    assert_eq!(
        actions[0],
        Some(LaunchActionDetail {
            file: "app.exe".to_owned(),
            new_window: true,
        })
    );
    assert_eq!(
        actions[1],
        Some(LaunchActionDetail {
            file: "preferred.exe".to_owned(),
            new_window: false,
        })
    );
    assert_eq!(
        actions[2],
        Some(LaunchActionDetail {
            file: "plain.pdf".to_owned(),
            new_window: false,
        })
    );
    assert_eq!(actions[3], None);
    assert_eq!(actions[4], None);
    assert_eq!(actions[5], None);
    assert_eq!(
        doc.page_annotation_launch_action_details(0)
            .expect("reads launch action details"),
        actions
    );
    assert_eq!(
        doc.open_action_launch_action().expect("reads open action"),
        Some(LaunchActionDetail {
            file: "open.pdf".to_owned(),
            new_window: true,
        })
    );
}

#[test]
fn refuses_malformed_launch_actions() {
    let cases = [
        ("<< /S /Launch >>", "missing /F"),
        ("<< /S /Launch /F 7 >>", "integer /F"),
        ("<< /S /Launch /F () >>", "empty /F"),
        (
            "<< /S /Launch /F << /Type /Filespec >> >>",
            "dictionary with no name",
        ),
        (
            "<< /S /Launch /F (a.exe) /NewWindow 1 >>",
            "integer /NewWindow",
        ),
        (
            "<< /S /Launch /F (a.exe) /NewWindow /Yes >>",
            "name /NewWindow",
        ),
        (
            "<< /S /Launch /F (a.exe) /NewWindow (yes) >>",
            "string /NewWindow",
        ),
    ];
    for (action, label) in cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
            format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
        ]);
        let doc = Document::open(&pdf[..]).expect("opens");
        let result = doc.page_annotation_launch_actions(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{label} returned {result:?}"
        );
    }
}

#[test]
fn authors_clears_and_preserves_launch_action_keys() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let action = LaunchActionDetail {
        file: "new.exe".to_owned(),
        new_window: true,
    };
    // Link 1 already has a launch action; link 2 has false NewWindow; link 3
    // has no action.
    edit.set_page_annotation_launch_action(0, 0, Some(&action))
        .expect("updates launch action");
    edit.set_page_annotation_launch_action(
        0,
        2,
        Some(&LaunchActionDetail {
            file: "fallback.exe".to_owned(),
            new_window: true,
        }),
    )
    .expect("sets launch action on link without action");
    edit.set_page_annotation_launch_action(
        0,
        3,
        Some(&LaunchActionDetail {
            file: "replace.exe".to_owned(),
            new_window: false,
        }),
    )
    .expect("replaces URI action");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_launch_actions(0)
        .expect("reads saved actions");
    assert_eq!(actions[0], Some(action.clone()));
    assert_eq!(
        actions[1],
        Some(LaunchActionDetail {
            file: "preferred.exe".to_owned(),
            new_window: false,
        })
    );
    assert_eq!(
        actions[2],
        Some(LaunchActionDetail {
            file: "fallback.exe".to_owned(),
            new_window: true,
        })
    );

    // Unrelated annotation keys and deprecated/other action keys survive.
    let link = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object");
    let dict = link.as_dict().expect("link dict");
    assert_eq!(
        dict.get(b"Contents")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("keep".to_owned())
    );
    let action_dict = dict
        .get(b"A")
        .and_then(|value| value.as_dict())
        .expect("action dict");
    assert_eq!(
        action_dict.get(b"S").and_then(|v| v.as_name()),
        Some(b"Launch".as_slice())
    );
    assert_eq!(
        action_dict
            .get(b"F")
            .and_then(|v| v.as_string())
            .map(PdfString::text_value),
        Some("new.exe".to_owned())
    );
    assert!(matches!(
        action_dict.get(b"NewWindow"),
        Some(Object::Boolean(true))
    ));
    assert!(action_dict.get(b"Win").and_then(|v| v.as_dict()).is_some());
    assert!(action_dict.get(b"Next").and_then(|v| v.as_dict()).is_some());
    let uri_object = reopened
        .get_object(ObjectId::new(7, 0))
        .expect("URI link object");
    let uri_action = uri_object
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .expect("replaced action dict");
    assert_eq!(
        uri_action.get(b"S").and_then(|v| v.as_name()),
        Some(b"Launch".as_slice())
    );
    assert!(uri_action.get(b"URI").is_some());

    // Setting false removes /NewWindow while keeping the action.
    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_launch_action(
        0,
        0,
        Some(&LaunchActionDetail {
            file: "new.exe".to_owned(),
            new_window: false,
        }),
    )
    .expect("clears NewWindow");
    let saved = edit.save_incremental().expect("saves false");
    let reopened = Document::open(&saved[..]).expect("reopens false");
    let actions = reopened
        .page_annotation_launch_actions(0)
        .expect("reads false NewWindow");
    assert_eq!(
        actions[0],
        Some(LaunchActionDetail {
            file: "new.exe".to_owned(),
            new_window: false,
        })
    );
    let action_dict = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link")
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .cloned()
        .expect("action dict");
    assert!(action_dict.get(b"NewWindow").is_none());
    assert!(action_dict.get(b"Win").is_some());
    assert!(action_dict.get(b"Next").is_some());

    // Clearing removes /A and keeps unrelated annotation keys.
    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_launch_action(0, 0, None)
        .expect("clears launch action");
    edit.set_page_annotation_launch_action_detail(0, 2, None)
        .expect("clears added launch action");
    let saved = edit.save_incremental().expect("saves cleared");
    let reopened = Document::open(&saved[..]).expect("reopens cleared");
    let actions = reopened
        .page_annotation_launch_actions(0)
        .expect("reads cleared actions");
    assert_eq!(actions[0], None);
    assert_eq!(actions[2], None);
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
    let dict = link.as_dict().expect("link dict");
    assert!(dict.get(b"A").is_none());
    assert!(dict.get(b"Contents").is_some());
}

#[test]
fn refuses_bad_launch_authoring_without_changing_page() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    assert!(
        edit.set_page_annotation_launch_action(
            0,
            3,
            Some(&LaunchActionDetail {
                file: String::new(),
                new_window: false,
            }),
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_launch_action(
            0,
            5,
            Some(&LaunchActionDetail {
                file: "x.exe".to_owned(),
                new_window: false,
            }),
        )
        .is_err()
    );
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_launch_actions(0)
        .expect("unchanged actions");
    assert_eq!(actions[3], None);
    // Not a Link annotation.
    assert!(
        edit.set_page_annotation_launch_action(
            0,
            5,
            Some(&LaunchActionDetail {
                file: "x.exe".to_owned(),
                new_window: false,
            }),
        )
        .is_err()
    );
}
