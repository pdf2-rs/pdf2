//! Reading and authoring `/Rendition` actions on `/Link` annotations
//! (§12.6.4.13, Table 211).

use pdf2::{Document, Error, MutableDocument, ObjectId, RenditionAction};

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

/// A one-page document whose page has a single `/Link` annotation `4 0 R`.
fn single_link_pdf(link: &str, extras: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        link.to_owned(),
    ];
    objects.extend(extras.iter().map(|extra| (*extra).to_owned()));
    build_pdf(&objects)
}

fn read_actions(pdf: &[u8]) -> pdf2::Result<Vec<Option<RenditionAction>>> {
    Document::open(pdf)?.page_annotation_rendition_actions(0)
}

fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>".to_owned(),
        "<< /Type /Rendition /S /MR /N (Clip) >>".to_owned(),
        "<< /Type /Annot /Subtype /Screen /Rect [0 0 100 100] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /NM (keep) /A << /S /Rendition /R 4 0 R /AN 5 0 R /OP 4 >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /NM (keep) /A << /S /Rendition /R 4 0 R >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A << /S /URI /URI (https://x.example) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 20 20] /A << /S /Rendition /R 4 0 R >> >>".to_owned(),
        "<< /S /Foo >>".to_owned(),
    ])
}

#[test]
fn rendition_actions_read_aligned_with_annots() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    let actions = doc.page_annotation_rendition_actions(0).expect("reads");
    assert_eq!(
        actions,
        vec![
            None,
            Some(RenditionAction {
                rendition: ObjectId::new(4, 0),
                annotation: Some(ObjectId::new(5, 0)),
                operation: Some(4),
            }),
            Some(RenditionAction {
                rendition: ObjectId::new(4, 0),
                annotation: None,
                operation: None,
            }),
            None,
            None,
        ]
    );
}

#[test]
fn selector_rendition_and_screen_without_rect_read() {
    let pdf = single_link_pdf(
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Rendition /R 5 0 R /AN 6 0 R /OP 0 >> >>",
        &[
            "<< /Type /Rendition /S /SR >>",
            "<< /Type /Annot /Subtype /Screen >>",
        ],
    );
    let actions = read_actions(&pdf).expect("reads");
    assert_eq!(
        actions,
        vec![Some(RenditionAction {
            rendition: ObjectId::new(5, 0),
            annotation: Some(ObjectId::new(6, 0)),
            operation: Some(0),
        })]
    );
}

#[test]
fn rendition_action_author_set_clear_round_trip() {
    let mut edit = MutableDocument::new(Document::open(&fixture()[..]).expect("opens"));
    let action = RenditionAction {
        rendition: ObjectId::new(4, 0),
        annotation: Some(ObjectId::new(5, 0)),
        operation: Some(2),
    };
    edit.set_page_annotation_rendition_action(0, 1, Some(&action))
        .expect("set");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let actions = reopened
        .page_annotation_rendition_actions(0)
        .expect("reads");
    assert_eq!(actions[0], None);
    assert_eq!(actions[1], Some(action.clone()));
    assert_eq!(
        actions[2],
        Some(RenditionAction {
            rendition: ObjectId::new(4, 0),
            annotation: None,
            operation: None,
        })
    );
    // Unrelated annotation entries survive the rewrite.
    let link = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("link object");
    let link = link.as_dict().expect("link dict");
    assert_eq!(link.get(b"NM"), Some(&pdf2::Object::string("keep")));
    let written = link
        .get(b"A")
        .and_then(pdf2::Object::as_dict)
        .expect("action dict");
    assert_eq!(written.get(b"OP"), Some(&pdf2::Object::Integer(2)));
    assert_eq!(
        written.get(b"R"),
        Some(&pdf2::Object::Reference(ObjectId::new(4, 0)))
    );

    // A rendition action with neither /AN nor /OP round-trips as absent fields.
    let minimal = RenditionAction {
        rendition: ObjectId::new(4, 0),
        annotation: None,
        operation: None,
    };
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_page_annotation_rendition_action(0, 1, Some(&minimal))
        .expect("set minimal");
    let saved = edit.save_incremental().expect("save minimal");
    let reopened = Document::open(&saved[..]).expect("reopen minimal");
    assert_eq!(
        reopened.page_annotation_rendition_actions(0).expect("read")[1],
        Some(minimal)
    );

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen clear"));
    edit.set_page_annotation_rendition_action(0, 1, None)
        .expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    assert_eq!(
        reopened.page_annotation_rendition_actions(0).expect("read")[1],
        None
    );
    let link = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("link after clear");
    let link = link.as_dict().expect("link dict");
    assert!(link.get(b"A").is_none());
    assert_eq!(link.get(b"NM"), Some(&pdf2::Object::string("keep")));
}

#[test]
fn rendition_action_clear_preserves_unrelated_action_keys() {
    let pdf = single_link_pdf(
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Rendition /R 5 0 R /OP 1 /Extra 7 >> >>",
        &["<< /Type /Rendition /S /MR >>"],
    );
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    edit.set_page_annotation_rendition_action(0, 0, None)
        .expect("clear");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let link = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("link object");
    let action = link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(pdf2::Object::as_dict)
        .expect("unrelated action key survives");
    assert!(action.get(b"S").is_none());
    assert!(action.get(b"R").is_none());
    assert!(action.get(b"OP").is_none());
    assert_eq!(action.get(b"Extra"), Some(&pdf2::Object::Integer(7)));
}

#[test]
fn rendition_action_author_refuses_before_mutating() {
    let fixture = fixture();
    let action = RenditionAction {
        rendition: ObjectId::new(4, 0),
        annotation: Some(ObjectId::new(5, 0)),
        operation: Some(0),
    };
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    // Non-rendition dictionary, missing object, non-screen annotation and
    // out-of-range operation are all refused.
    let mut bad = action.clone();
    bad.rendition = ObjectId::new(10, 0);
    assert!(
        edit.set_page_annotation_rendition_action(0, 1, Some(&bad))
            .is_err()
    );
    bad.rendition = ObjectId::new(99, 0);
    assert!(
        edit.set_page_annotation_rendition_action(0, 1, Some(&bad))
            .is_err()
    );
    bad = action.clone();
    bad.annotation = Some(ObjectId::new(8, 0));
    assert!(
        edit.set_page_annotation_rendition_action(0, 1, Some(&bad))
            .is_err()
    );
    bad.annotation = Some(ObjectId::new(99, 0));
    assert!(
        edit.set_page_annotation_rendition_action(0, 1, Some(&bad))
            .is_err()
    );
    for operation in [Some(-1), Some(5)] {
        bad = action.clone();
        bad.operation = operation;
        assert!(
            edit.set_page_annotation_rendition_action(0, 1, Some(&bad))
                .is_err()
        );
    }
    // Non-link annotation and out-of-range indexes are refused.
    assert!(
        edit.set_page_annotation_rendition_action(0, 4, Some(&action))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_rendition_action(0, 9, Some(&action))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_rendition_action(7, 0, Some(&action))
            .is_err()
    );
    // Nothing changed: the saved file still reads the original actions.
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let actions = reopened.page_annotation_rendition_actions(0).expect("read");
    assert_eq!(actions[1].as_ref().map(|a| a.operation), Some(Some(4)));
}

#[test]
fn rendition_action_malformed_entries_are_refused() {
    let cases: &[(&str, &[&str])] = &[
        ("/S /Rendition", &[]),
        ("/S /Rendition /R << /S /MR >>", &[]),
        ("/S /Rendition /R 5 0 R", &["<< /S /Foo >>"]),
        ("/S /Rendition /R 5 0 R", &["<< /Type /Rendition >>"]),
        ("/S /Rendition /R 5 0 R", &["<< /S 7 >>"]),
        ("/S /Rendition /R 5 0 R", &["<< /S /MC >>"]),
        ("/S /Rendition /R 5 0 R", &["42"]),
        ("/S /Rendition /R 9 0 R", &[]),
        (
            "/S /Rendition /R 5 0 R /AN << /Subtype /Screen >>",
            &["<< /Type /Rendition /S /MR >>"],
        ),
        (
            "/S /Rendition /R 5 0 R /AN 6 0 R",
            &["<< /Type /Rendition /S /MR >>", "<< /Subtype /Link >>"],
        ),
        (
            "/S /Rendition /R 5 0 R /AN 6 0 R",
            &["<< /Type /Rendition /S /MR >>", "42"],
        ),
        (
            "/S /Rendition /R 5 0 R /OP 5",
            &["<< /Type /Rendition /S /MR >>"],
        ),
        (
            "/S /Rendition /R 5 0 R /OP -1",
            &["<< /Type /Rendition /S /MR >>"],
        ),
        (
            "/S /Rendition /R 5 0 R /OP 1.5",
            &["<< /Type /Rendition /S /MR >>"],
        ),
        (
            "/S /Rendition /R 5 0 R /OP /One",
            &["<< /Type /Rendition /S /MR >>"],
        ),
    ];
    for (action, extras) in cases {
        let pdf = single_link_pdf(
            &format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << {action} >> >>"),
            extras,
        );
        assert!(
            read_actions(&pdf).is_err(),
            "expected malformed for action `{action}` with extras {extras:?}"
        );
    }
}

#[test]
fn rendition_action_limits_and_non_rendition_actions() {
    let mut rendition = String::from("<< /S /MR");
    for index in 0..4096 {
        rendition.push_str(&format!(" /K{index} 1"));
    }
    rendition.push_str(" >>");
    let pdf = single_link_pdf(
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Rendition /R 5 0 R >> >>",
        &[&rendition],
    );
    let error = read_actions(&pdf).expect_err("4097 entries exceed the cap");
    assert!(matches!(error, Error::TooMany { .. }));

    let pdf = single_link_pdf(
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://x.example) >> >>",
        &[],
    );
    assert_eq!(
        read_actions(&pdf).expect("non-rendition action"),
        vec![None]
    );

    let pdf = single_link_pdf(
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A 42 >>",
        &[],
    );
    assert_eq!(
        read_actions(&pdf).expect("non-dictionary action"),
        vec![None]
    );
}

#[test]
fn rendition_screen_annotation_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let screen = format!("<< /Type /Annot /Subtype /Screen{extras} >>");
    let pdf = single_link_pdf(
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Rendition /R 5 0 R /AN 6 0 R >> >>",
        &["<< /S /MR >>", &screen],
    );
    let error = read_actions(&pdf).expect_err("4097 entries exceed the cap");
    assert!(matches!(error, Error::TooMany { .. }));
}
