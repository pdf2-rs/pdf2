//! `/Thread` action `/B` bead selector reads, authoring and preservation
//! (ISO 32000-2 §12.6.4.7 Table 209).

use pdf2::{
    Document, Error, MutableDocument, Object, ObjectId, ThreadActionDetail, ThreadBeadSelector,
    ThreadDestination,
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

fn base_objects(annots: &str, link: String) -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{annots}] >>"),
        "<< /Type /Thread /F 5 0 R >>".to_owned(),
        "<< /Type /Bead /P 3 0 R /R [0 0 10 10] >>".to_owned(),
        link,
    ]
}

fn read_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] >>".to_owned(),
        "<< /Type /Thread /F 5 0 R >>".to_owned(),
        "<< /Type /Bead /P 3 0 R /R [0 0 10 10] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Contents (keep) /A << /S /Thread /F (story.pdf) /D 4 0 R /B 0 /Custom (keep) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /A << /S /Thread /D 4 0 R /B 5 0 R >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /A << /S /Thread /D 4 0 R >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /A << /S /URI /URI (https://example.test) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /A << /S /Thread /D 4 0 R >> >>".to_owned(),
    ])
}

#[test]
fn thread_action_reads_bead_index_reference_absent_and_non_link() {
    let document = Document::open(read_fixture()).expect("opens");
    let actions = document
        .page_annotation_thread_actions(0)
        .expect("thread actions");
    assert_eq!(actions.len(), 5);
    assert_eq!(
        actions[0],
        Some(ThreadActionDetail {
            file: Some("story.pdf".to_owned()),
            destination: ThreadDestination::Reference(ObjectId::new(4, 0)),
            bead: Some(ThreadBeadSelector::Index(0)),
        })
    );
    assert_eq!(
        actions[1],
        Some(ThreadActionDetail {
            file: None,
            destination: ThreadDestination::Reference(ObjectId::new(4, 0)),
            bead: Some(ThreadBeadSelector::Reference(ObjectId::new(5, 0))),
        })
    );
    assert_eq!(
        actions[2],
        Some(ThreadActionDetail {
            file: None,
            destination: ThreadDestination::Reference(ObjectId::new(4, 0)),
            bead: None,
        })
    );
    assert_eq!(actions[3], None);
    assert_eq!(actions[4], None);
}

fn one_action(action: &str, extra: &[&str]) -> Result<Document, Error> {
    let link = format!("<< /Type /Annot /Subtype /Link /A << {action} >> >>");
    let mut objects = base_objects("6 0 R", link);
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    Document::open(build_pdf(&objects))
}

#[test]
fn thread_action_accepts_thread_index_and_direct_thread_dictionary() {
    let document = one_action("/S /Thread /D 0", &[]).expect("opens");
    let actions = document
        .page_annotation_thread_actions(0)
        .expect("thread index");
    assert_eq!(
        actions[0],
        Some(ThreadActionDetail {
            file: None,
            destination: ThreadDestination::Index(0),
            bead: None,
        })
    );

    let document =
        one_action("/S /Thread /D << /Type /Thread /F 5 0 R >> /B 1", &[]).expect("opens");
    let actions = document
        .page_annotation_thread_actions(0)
        .expect("direct thread dictionary");
    assert!(matches!(
        &actions[0],
        Some(ThreadActionDetail {
            destination: ThreadDestination::Dictionary(_),
            bead: Some(ThreadBeadSelector::Index(1)),
            ..
        })
    ));
}

#[test]
fn thread_action_refuses_invalid_bead_selectors() {
    let cases = [
        ("/S /Thread /D 4 0 R /B -1", &[][..]),
        ("/S /Thread /D 4 0 R /B (first)", &[][..]),
        ("/S /Thread /D 4 0 R /B << /Type /Bead >>", &[][..]),
        ("/S /Thread /D 4 0 R /B 7 0 R", &["42"][..]),
        (
            "/S /Thread /D 4 0 R /B 7 0 R",
            &["<< /Type /Bead /R [0 0 1 1] >>"][..],
        ),
        (
            "/S /Thread /D 4 0 R /B 7 0 R",
            &["<< /Type /Bead /P 3 0 R >>"][..],
        ),
    ];
    for (action, extra) in cases {
        let document = one_action(action, extra).expect("opens");
        let result = document.page_annotation_thread_actions(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {action}, got {result:?}"
        );
    }
    let document = Document::open(build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1 1] /Annots [6 0 R] >>".to_owned(),
        "<< /Type /Thread /F 5 0 R >>".to_owned(),
        "<< /Type /Bead /P 3 0 R /R [0 0 1 1] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /A << /S /Thread /D 4 0 R /B 7 0 R >> >>".to_owned(),
        "<< /Type /Bead /P 9 0 R /R [0 0 1 1] >>".to_owned(),
    ]))
    .expect("opens");
    assert!(matches!(
        document.page_annotation_thread_actions(0),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn thread_action_refuses_malformed_destination_and_file() {
    let cases = [
        "/S /Thread",
        "/S /Thread /D -1",
        "/S /Thread /D (thread)",
        "/S /Thread /D [4 0 R]",
        "/S /Thread /D 7 0 R",
        "/S /Thread /D << /Type /Thread /F 7 0 R >>",
        "/S /Thread /D 4 0 R /F 7 0 R",
        "/S /Thread /D 4 0 R /F ()",
        "/S /Thread /D 4 0 R /F << /UF 7 0 R >>",
        "/S /Thread /D 4 0 R /F << /Other (x) >>",
    ];
    for action in cases {
        let document = one_action(action, &["42", "3"]).expect("opens");
        let result = document.page_annotation_thread_actions(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {action}, got {result:?}"
        );
    }
}

#[test]
fn authoring_bead_preserves_destination_file_and_unrelated_keys() {
    let fixture = build_pdf(&base_objects(
        "6 0 R",
        "<< /Type /Annot /Subtype /Link /Contents (keep) /A << /S /Thread /F (story.pdf) /D 4 0 R /B 0 /Custom (keep) >> >>"
            .to_owned(),
    ));
    let mut edit = MutableDocument::new(Document::open(fixture).expect("opens"));
    edit.set_page_annotation_thread_bead(0, 0, Some(&ThreadBeadSelector::Index(1)))
        .expect("set bead index");
    let saved = edit.save_incremental().expect("save index");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_thread_actions(0).expect("read"),
        vec![Some(ThreadActionDetail {
            file: Some("story.pdf".to_owned()),
            destination: ThreadDestination::Reference(ObjectId::new(4, 0)),
            bead: Some(ThreadBeadSelector::Index(1)),
        })]
    );
    let annot = reopened.get_object(ObjectId::new(6, 0)).expect("annot");
    let action = annot
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(Object::as_dict)
        .expect("action dict");
    assert!(action.get(b"Custom").is_some());
    assert!(action.get(b"F").is_some());
    assert!(action.get(b"D").is_some());

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_page_annotation_thread_bead(
        0,
        0,
        Some(&ThreadBeadSelector::Reference(ObjectId::new(5, 0))),
    )
    .expect("set bead reference");
    let saved = edit.save_incremental().expect("save reference");
    let reopened = Document::open(&saved[..]).expect("reopen reference");
    assert_eq!(
        reopened.page_annotation_thread_actions(0).expect("read")[0]
            .as_ref()
            .and_then(|action| action.bead.clone()),
        Some(ThreadBeadSelector::Reference(ObjectId::new(5, 0)))
    );

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_page_annotation_thread_bead(0, 0, None)
        .expect("clear bead");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    let action = reopened.page_annotation_thread_actions(0).expect("read");
    assert_eq!(action[0].as_ref().map(|action| &action.bead), Some(&None));
    assert_eq!(
        action[0].as_ref().map(|action| &action.file),
        Some(&Some("story.pdf".to_owned()))
    );
    let raw = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("annot")
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(Object::as_dict)
        .cloned()
        .expect("action");
    assert!(raw.get(b"Custom").is_some());
    assert!(raw.get(b"D").is_some());
    assert!(raw.get(b"F").is_some());
}

#[test]
fn authoring_full_thread_action_round_trips_and_clears() {
    let fixture = build_pdf(&base_objects(
        "6 0 R",
        "<< /Type /Annot /Subtype /Link /Contents (keep) /A << /S /URI /URI (https://old.test) /Custom (keep) >> >>"
            .to_owned(),
    ));
    let mut edit = MutableDocument::new(Document::open(fixture).expect("opens"));
    let action = ThreadActionDetail {
        file: Some("remote.pdf".to_owned()),
        destination: ThreadDestination::Index(2),
        bead: Some(ThreadBeadSelector::Index(1)),
    };
    edit.set_page_annotation_thread_action(0, 0, Some(&action))
        .expect("set thread action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_thread_actions(0).expect("read"),
        vec![Some(action)]
    );
    let raw = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("annot")
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(Object::as_dict)
        .cloned()
        .expect("action");
    assert!(raw.get(b"Custom").is_some());

    let with_bead_ref = ThreadActionDetail {
        file: None,
        destination: ThreadDestination::Reference(ObjectId::new(4, 0)),
        bead: Some(ThreadBeadSelector::Reference(ObjectId::new(5, 0))),
    };
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_page_annotation_thread_action(0, 0, Some(&with_bead_ref))
        .expect("replace");
    let saved = edit.save_incremental().expect("save replace");
    let reopened = Document::open(&saved[..]).expect("reopen replace");
    assert_eq!(
        reopened.page_annotation_thread_actions(0).expect("read"),
        vec![Some(with_bead_ref)]
    );

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen clear"));
    edit.set_page_annotation_thread_action(0, 0, None)
        .expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    assert_eq!(
        reopened.page_annotation_thread_actions(0).expect("read"),
        vec![None]
    );
    let annot = reopened.get_object(ObjectId::new(6, 0)).expect("annot");
    let dict = annot.as_dict().expect("dict");
    assert!(dict.get(b"A").is_none());
    assert!(dict.get(b"Contents").is_some());
}

#[test]
fn authoring_refuses_bad_bead_and_action_before_mutating() {
    let fixture = build_pdf(&base_objects(
        "6 0 R",
        "<< /Type /Annot /Subtype /Link /A << /S /Thread /F (story.pdf) /D 4 0 R /B 0 >> >>"
            .to_owned(),
    ));
    let mut edit = MutableDocument::new(Document::open(fixture).expect("opens"));
    let before = edit.save_incremental().expect("baseline");
    assert!(
        edit.set_page_annotation_thread_bead(0, 0, Some(&ThreadBeadSelector::Index(usize::MAX)))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_thread_bead(
            0,
            0,
            Some(&ThreadBeadSelector::Reference(ObjectId::new(99, 0)))
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_thread_action(
            0,
            0,
            Some(&ThreadActionDetail {
                file: Some(String::new()),
                destination: ThreadDestination::Index(0),
                bead: None,
            })
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_thread_action(
            0,
            0,
            Some(&ThreadActionDetail {
                file: None,
                destination: ThreadDestination::Reference(ObjectId::new(99, 0)),
                bead: None,
            })
        )
        .is_err()
    );
    let after = edit.save_incremental().expect("after");
    assert_eq!(before, after);
}
