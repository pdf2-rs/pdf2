//! Reading and authoring `/Launch` action `/Win` platform dictionaries
//! (§12.6.4.6, Tables 207 and 208).

use pdf2::{
    Document, Error, LaunchWinDetail, LaunchWinOperation, MutableDocument, Object, ObjectId,
    PdfString,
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

// Objects: 1 catalog with a /Win open action, 2 pages, 3 page, 4 link with a
// full /Win dictionary and /Next, 5 link with an indirect /Win /F and no
// action /F, 6 link with a URI action carrying /Win, 7 link launch without
// /Win, 8 link without an action, 9 non-annotation dictionary, 10 indirect
// file name string.
fn fixture() -> Vec<u8> {
    build_pdf(&[
        r"<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Launch /Win << /F (open-viewer.exe) /D (C:\\Open) /P (/q) /O (print) >> >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>".to_owned(),
        r"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (keep) /A << /S /Launch /F (app.exe) /NewWindow true /Next << /S /URI /URI (https://next.example) >> /Win << /F (legacy.exe) /D (C:\\Legacy) /P (-flag) /O (open) /X (keep) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Win << /F 10 0 R /P (only-params) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://old.example) /Win << /F (ignored.exe) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /F (plain.exe) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>".to_owned(),
        "<< /NotAnAnnotation true >>".to_owned(),
        "(indirect.exe)".to_owned(),
    ])
}

#[test]
fn reads_win_platform_dictionaries() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    let details = doc
        .page_annotation_launch_win_details(0)
        .expect("reads win dictionaries");
    assert_eq!(details.len(), 6);
    assert_eq!(
        details[0],
        Some(LaunchWinDetail {
            file: "legacy.exe".to_owned(),
            directory: Some(r"C:\Legacy".to_owned()),
            operation: Some(LaunchWinOperation::Open),
            parameters: Some("-flag".to_owned()),
        })
    );
    assert_eq!(
        details[1],
        Some(LaunchWinDetail {
            file: "indirect.exe".to_owned(),
            directory: None,
            operation: None,
            parameters: Some("only-params".to_owned()),
        })
    );
    assert_eq!(details[2], None);
    assert_eq!(details[3], None);
    assert_eq!(details[4], None);
    assert_eq!(details[5], None);
    assert_eq!(
        doc.open_action_launch_win_detail()
            .expect("reads open action win"),
        Some(LaunchWinDetail {
            file: "open-viewer.exe".to_owned(),
            directory: Some(r"C:\Open".to_owned()),
            operation: Some(LaunchWinOperation::Print),
            parameters: Some("/q".to_owned()),
        })
    );
}

#[test]
fn refuses_malformed_win_dictionaries() {
    let cases = [
        ("<< /S /Launch /Win 7 >>", "non-dictionary /Win"),
        ("<< /S /Launch /Win << /D (x) >> >>", "missing /F"),
        ("<< /S /Launch /Win << /F 7 >> >>", "integer /F"),
        ("<< /S /Launch /Win << /F () >> >>", "empty /F"),
        ("<< /S /Launch /Win << /F (a.exe) /D 7 >> >>", "integer /D"),
        ("<< /S /Launch /Win << /F (a.exe) /P 7 >> >>", "integer /P"),
        ("<< /S /Launch /Win << /F (a.exe) /O 7 >> >>", "integer /O"),
        (
            "<< /S /Launch /Win << /F (a.exe) /O /print >> >>",
            "name /O",
        ),
        (
            "<< /S /Launch /Win << /F (a.exe) /O (bogus) >> >>",
            "unknown /O",
        ),
        (
            "<< /S /Launch /Win << /F (a.exe) /O <FEFF007000720069006E0074> >> >>",
            "UTF-16 /O",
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
        let result = doc.page_annotation_launch_win_details(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{label} returned {result:?}"
        );
    }

    // The catalog's /OpenAction validates its /Win dictionary the same way.
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Launch /Win << /F () >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        doc.open_action_launch_win_detail(),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn caps_win_dictionary_entries_and_text() {
    let mut win = String::from("<< /F (huge.exe)");
    for index in 0..=4096 {
        win.push_str(&format!(" /K{index} 0"));
    }
    win.push_str(" >>");
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Win {win} >> >>"
        ),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert_eq!(
        doc.page_annotation_launch_win_details(0),
        Err(Error::TooMany {
            what: "a /Launch action /Win dictionary's entries",
            limit: 4096,
        })
    );

    let long = "a".repeat(4097);
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Win << /F ({long}) >> >> >>"
        ),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        doc.page_annotation_launch_win_details(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn authors_round_trips_and_clears_win_dictionaries() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let detail = LaunchWinDetail {
        file: r"C:\Tools\new.exe".to_owned(),
        directory: Some(r"C:\New".to_owned()),
        operation: Some(LaunchWinOperation::Print),
        parameters: Some("/s".to_owned()),
    };
    edit.set_page_annotation_launch_win_detail(0, 0, Some(&detail))
        .expect("updates win dictionary");
    edit.set_page_annotation_launch_win_detail(
        0,
        4,
        Some(&LaunchWinDetail {
            file: "from-scratch.exe".to_owned(),
            directory: None,
            operation: None,
            parameters: None,
        }),
    )
    .expect("creates launch action with win dictionary");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");

    let details = reopened
        .page_annotation_launch_win_details(0)
        .expect("reads saved win dictionaries");
    assert_eq!(details[0], Some(detail.clone()));
    assert_eq!(
        details[4],
        Some(LaunchWinDetail {
            file: "from-scratch.exe".to_owned(),
            directory: None,
            operation: None,
            parameters: None,
        })
    );

    // Existing action keys, annotation keys and unknown /Win keys survive.
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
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
        Some("app.exe".to_owned())
    );
    assert!(matches!(
        action_dict.get(b"NewWindow"),
        Some(Object::Boolean(true))
    ));
    assert!(
        action_dict
            .get(b"Next")
            .and_then(|value| value.as_dict())
            .is_some()
    );
    let win = action_dict
        .get(b"Win")
        .and_then(|value| value.as_dict())
        .expect("win dict");
    assert_eq!(
        win.get(b"X")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("keep".to_owned())
    );

    // Optional entries are removed when their detail fields are absent.
    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_launch_win_detail(
        0,
        0,
        Some(&LaunchWinDetail {
            file: "new.exe".to_owned(),
            directory: None,
            operation: None,
            parameters: None,
        }),
    )
    .expect("clears optional win entries");
    let saved = edit.save_incremental().expect("saves optional");
    let reopened = Document::open(&saved[..]).expect("reopens optional");
    assert_eq!(
        reopened
            .page_annotation_launch_win_details(0)
            .expect("reads optional")[0],
        Some(LaunchWinDetail {
            file: "new.exe".to_owned(),
            directory: None,
            operation: None,
            parameters: None,
        })
    );

    // Clearing removes only /Win and keeps the launch action intact.
    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_launch_win_detail(0, 0, None)
        .expect("clears win dictionary");
    let saved = edit.save_incremental().expect("saves cleared");
    let reopened = Document::open(&saved[..]).expect("reopens cleared");
    assert_eq!(
        reopened
            .page_annotation_launch_win_details(0)
            .expect("reads cleared")[0],
        None
    );
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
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
    assert!(action_dict.get(b"Win").is_none());
    assert_eq!(
        action_dict.get(b"S").and_then(|v| v.as_name()),
        Some(b"Launch".as_slice())
    );
    assert_eq!(
        action_dict
            .get(b"F")
            .and_then(|v| v.as_string())
            .map(PdfString::text_value),
        Some("app.exe".to_owned())
    );
    assert!(matches!(
        action_dict.get(b"NewWindow"),
        Some(Object::Boolean(true))
    ));
    assert!(action_dict.get(b"Next").is_some());
    // The open action's /Win is untouched.
    assert!(
        reopened
            .open_action_launch_win_detail()
            .expect("open")
            .is_some()
    );
}

#[test]
fn refuses_bad_win_authoring_without_changing_page() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    assert!(matches!(
        edit.set_page_annotation_launch_win_detail(
            0,
            0,
            Some(&LaunchWinDetail {
                file: String::new(),
                directory: None,
                operation: None,
                parameters: None,
            }),
        ),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_page_annotation_launch_win_detail(
            0,
            0,
            Some(&LaunchWinDetail {
                file: "a".repeat(4097),
                directory: None,
                operation: None,
                parameters: None,
            }),
        ),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        edit.set_page_annotation_launch_win_detail(
            0,
            0,
            Some(&LaunchWinDetail {
                file: "ok.exe".to_owned(),
                directory: None,
                operation: None,
                parameters: Some("p".repeat(4097)),
            }),
        ),
        Err(Error::TooMany { .. })
    ));
    // Non-link annotation and out-of-range index.
    assert!(
        edit.set_page_annotation_launch_win_detail(
            0,
            5,
            Some(&LaunchWinDetail {
                file: "ok.exe".to_owned(),
                directory: None,
                operation: None,
                parameters: None,
            }),
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_launch_win_detail(0, 9, None)
            .is_err()
    );
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_launch_win_details(0)
            .expect("reads unchanged")[0],
        Some(LaunchWinDetail {
            file: "legacy.exe".to_owned(),
            directory: Some(r"C:\Legacy".to_owned()),
            operation: Some(LaunchWinOperation::Open),
            parameters: Some("-flag".to_owned()),
        })
    );
}
