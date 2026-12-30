//! Reading and authoring `/Movie` actions (§12.6.4.16, Table 202).

use pdf2::{Dictionary, Error, MovieAction, MutableDocument, Object, ObjectId};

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

// Objects: 1 catalog, 2 pages, 3 page, 4 movie annotation, 5 link with an
// existing movie action and unrelated entries, 6 link with a URI action,
// 7 link without an action, 8 non-annotation dictionary.
fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /T (Clip) >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (keep) /A << /S /Movie /Annotation 4 0 R /Operation /Pause /Next << /S /URI /URI (https://next.example) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://old.example) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>".to_owned(),
        "<< /NotAnAnnotation true >>".to_owned(),
    ])
}

#[test]
fn reads_movie_actions_aligned_to_annots() {
    let doc = pdf2::Document::open(&fixture()[..]).expect("opens");
    let actions = doc
        .page_annotation_movie_actions(0)
        .expect("reads movie actions");
    assert_eq!(actions.len(), 5);
    assert_eq!(actions[0], None);
    assert_eq!(
        actions[1],
        Some(MovieAction {
            annotation: ObjectId::new(4, 0),
            operation: Some("Pause".to_owned()),
        })
    );
    assert_eq!(actions[2], None);
    assert_eq!(actions[3], None);
    assert_eq!(actions[4], None);
}

#[test]
fn authors_and_clears_movie_action_round_trip() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(pdf2::Document::open(&fixture[..]).expect("opens"));
    let action = MovieAction {
        annotation: ObjectId::new(4, 0),
        operation: Some("Resume".to_owned()),
    };
    // Link 1 already has a movie action; link 2 has a URI action; link 3 has
    // no action.
    edit.set_page_annotation_movie_action(0, 1, Some(&action))
        .expect("replaces movie action");
    edit.set_page_annotation_movie_action(0, 2, Some(&action))
        .expect("replaces URI action");
    edit.set_page_annotation_movie_action(
        0,
        3,
        Some(&MovieAction {
            annotation: ObjectId::new(4, 0),
            operation: None,
        }),
    )
    .expect("sets default operation");
    let saved = edit.save_incremental().expect("saves");
    let reopened = pdf2::Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_movie_actions(0)
        .expect("reads saved actions");
    assert_eq!(actions[1], Some(action.clone()));
    assert_eq!(actions[2], Some(action.clone()));
    assert_eq!(
        actions[3],
        Some(MovieAction {
            annotation: ObjectId::new(4, 0),
            operation: None,
        })
    );

    // Unrelated annotation and action keys were preserved.
    let link = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("link object");
    let dict = link.as_dict().expect("link dict");
    assert_eq!(
        dict.get(b"Contents")
            .and_then(|value| value.as_string())
            .map(pdf2::PdfString::text_value),
        Some("keep".to_owned())
    );
    let action_dict = dict
        .get(b"A")
        .and_then(|value| value.as_dict())
        .expect("action dict");
    assert!(action_dict.get(b"Next").and_then(|v| v.as_dict()).is_some());
    let uri_link = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("link object");
    let uri_action = uri_link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(|value| value.as_dict())
        .expect("action dict");
    assert!(uri_action.get(b"URI").is_some());

    // Clearing removes only /A and keeps unrelated annotation keys.
    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_movie_action(0, 1, None)
        .expect("clears movie action");
    edit.set_page_annotation_movie_action(0, 2, None)
        .expect("clears replaced action");
    let saved = edit.save_incremental().expect("saves cleared");
    let reopened = pdf2::Document::open(&saved[..]).expect("reopens cleared");
    let actions = reopened
        .page_annotation_movie_actions(0)
        .expect("reads cleared actions");
    assert_eq!(actions[1], None);
    assert_eq!(actions[2], None);
    assert_eq!(
        actions[3],
        Some(MovieAction {
            annotation: ObjectId::new(4, 0),
            operation: None,
        })
    );
    let link = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("link object");
    let dict = link.as_dict().expect("link dict");
    assert!(dict.get(b"A").is_none());
    assert!(dict.get(b"Contents").is_some());
}

#[test]
fn refuses_malformed_movie_actions() {
    let valid_target = "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] >>";
    let cases = [
        ("<< /S /Movie >>", valid_target, None),
        (
            "<< /S /Movie /Annotation << /Subtype /Movie >> >>",
            valid_target,
            None,
        ),
        ("<< /S /Movie /Annotation 9 0 R >>", valid_target, None),
        (
            "<< /S /Movie /Annotation 6 0 R >>",
            valid_target,
            Some("<< /NotAnAnnotation true >>"),
        ),
        (
            "<< /S /Movie /Annotation 4 0 R /Operation /FastForward >>",
            valid_target,
            None,
        ),
        (
            "<< /S /Movie /Annotation 4 0 R /Operation 7 >>",
            valid_target,
            None,
        ),
    ];
    for (action, target, extra) in cases {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>"
                .to_owned(),
            target.to_owned(),
            format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
        ];
        if let Some(extra) = extra {
            objects.push(extra.to_owned());
        } else {
            objects.push("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>".to_owned());
        }
        let pdf = build_pdf(&objects);
        let doc = pdf2::Document::open(&pdf[..]).expect("opens");
        let result = doc.page_annotation_movie_actions(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "action `{action}` returned {result:?}"
        );
    }

    // A reference to a non-Movie annotation is refused.
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Movie /Annotation 4 0 R >> >>"
            .to_owned(),
    ]);
    let doc = pdf2::Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        doc.page_annotation_movie_actions(0),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn refuses_bad_authoring_inputs_without_changing_the_page() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(pdf2::Document::open(&fixture[..]).expect("opens"));
    let before = edit.save_incremental().expect("saves base");
    let bad_targets = [
        ObjectId::new(6, 0),
        ObjectId::new(8, 0),
        ObjectId::new(99, 0),
    ];
    for annotation in bad_targets {
        assert!(
            edit.set_page_annotation_movie_action(
                0,
                2,
                Some(&MovieAction {
                    annotation,
                    operation: None,
                }),
            )
            .is_err()
        );
    }
    assert!(
        edit.set_page_annotation_movie_action(
            0,
            2,
            Some(&MovieAction {
                annotation: ObjectId::new(4, 0),
                operation: Some("FastForward".to_owned()),
            }),
        )
        .is_err()
    );
    // Not a Link annotation.
    assert!(
        edit.set_page_annotation_movie_action(
            0,
            0,
            Some(&MovieAction {
                annotation: ObjectId::new(4, 0),
                operation: None,
            }),
        )
        .is_err()
    );
    // Annotation index out of range.
    assert!(
        edit.set_page_annotation_movie_action(
            0,
            9,
            Some(&MovieAction {
                annotation: ObjectId::new(4, 0),
                operation: None,
            }),
        )
        .is_err()
    );
    let after = edit.save_incremental().expect("saves unchanged");
    assert_eq!(before, after);
}

#[test]
fn movie_action_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let action = format!("<< /S /Movie /Annotation 4 0 R{extras} >>");
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
    ]);
    let doc = pdf2::Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        doc.page_annotation_movie_actions(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn movie_target_annotation_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let target = format!("<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10]{extras} >>");
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>".to_owned(),
        target,
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Movie /Annotation 4 0 R >> >>"
            .to_owned(),
    ]);
    let doc = pdf2::Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        doc.page_annotation_movie_actions(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn authoring_uses_the_overlay_action_dictionary() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A 6 0 R >>".to_owned(),
        "<< /S /URI /URI (https://base.example) /Keep 1 >>".to_owned(),
    ]);
    let mut edit = MutableDocument::new(pdf2::Document::open(&pdf[..]).expect("opens"));
    let mut updated = Dictionary::new();
    updated.insert("Keep", Object::Integer(2));
    edit.set_object(ObjectId::new(6, 0), Object::Dictionary(updated));
    edit.set_page_annotation_movie_action(
        0,
        1,
        Some(&MovieAction {
            annotation: ObjectId::new(4, 0),
            operation: None,
        }),
    )
    .expect("sets movie action");
    let saved = edit.save_incremental().expect("saves");
    let reopened = pdf2::Document::open(&saved[..]).expect("reopens");
    let link = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("link object");
    let action = link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(Object::as_dict)
        .expect("movie action dictionary");
    assert_eq!(action.get(b"Keep").and_then(Object::as_integer), Some(2));
}
