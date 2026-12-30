//! Reading and authoring `/GoTo3DView` actions (§12.6.4.16).

use pdf2::{
    Document, Error, GoTo3DView, GoTo3DViewTarget, MutableDocument, Object, ObjectId, PdfString,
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

/// Object 4 is a 3D annotation, object 5 a link with a `/GoTo3DView` action
/// using a text view name, object 6 a link with an integer view index,
/// object 7 a link with a keyword view name, and object 8 a URI link.
fn read_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] /3DD 9 0 R >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /A << /S /GoTo3DView /TA 4 0 R /V (Overview) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 0 30 10] /A << /S /GoTo3DView /TA 4 0 R /V 2 >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [30 0 40 10] /A << /S /GoTo3DView /TA 4 0 R /V /F >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [40 0 50 10] /A << /S /URI /URI (https://example.test) >> >>".to_owned(),
        "<< /Type /3D >>".to_owned(),
    ])
}

fn author_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (keep) >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /A << /S /GoTo3DView /TA 4 0 R /V 0 >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [20 0 30 10] >>".to_owned(),
    ])
}

#[test]
fn goto3dview_reads_link_actions_aligned_to_annots() {
    let bytes = read_fixture();
    let document = Document::open(&bytes[..]).expect("opens");
    let actions = document
        .page_annotation_goto3dview_actions(0)
        .expect("goto3dview actions");
    assert_eq!(actions.len(), 5);
    assert_eq!(actions[0], None);
    assert_eq!(
        actions[1],
        Some(GoTo3DView {
            annotation: ObjectId::new(4, 0),
            view: Some(GoTo3DViewTarget::Name("Overview".to_owned())),
        })
    );
    assert_eq!(
        actions[2],
        Some(GoTo3DView {
            annotation: ObjectId::new(4, 0),
            view: Some(GoTo3DViewTarget::Index(2)),
        })
    );
    assert_eq!(
        actions[3],
        Some(GoTo3DView {
            annotation: ObjectId::new(4, 0),
            view: Some(GoTo3DViewTarget::Name("F".to_owned())),
        })
    );
    assert_eq!(actions[4], None);
}

#[test]
fn goto3dview_author_set_replace_and_clear_round_trip() {
    let fixture = author_fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let target = ObjectId::new(4, 0);
    let named = GoTo3DView {
        annotation: target,
        view: Some(GoTo3DViewTarget::Name("Overview".to_owned())),
    };
    let indexed = GoTo3DView {
        annotation: target,
        view: Some(GoTo3DViewTarget::Index(3)),
    };
    edit.set_page_annotation_goto3dview_action(0, 1, Some(&named))
        .expect("set named");
    edit.set_page_annotation_goto3dview_action(0, 2, Some(&indexed))
        .expect("replace indexed");
    let saved = edit.save_incremental().expect("save");

    let reopened = Document::open(&saved[..]).expect("reopen");
    let actions = reopened
        .page_annotation_goto3dview_actions(0)
        .expect("read back");
    assert_eq!(actions[0], None);
    assert_eq!(actions[1], Some(named.clone()));
    assert_eq!(actions[2], Some(indexed.clone()));
    assert_eq!(actions[3], None);
    let annot = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("link object");
    assert_eq!(
        annot.as_dict().and_then(|dict| dict.get(b"Contents")),
        Some(&Object::String({
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value("keep");
            string
        }))
    );

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen clear"));
    clear
        .set_page_annotation_goto3dview_action(0, 1, None)
        .expect("clear first");
    clear
        .set_page_annotation_goto3dview_action(0, 2, None)
        .expect("clear second");
    let saved = clear.save_incremental().expect("save cleared");
    let reopened = Document::open(&saved[..]).expect("reopen cleared");
    assert_eq!(
        reopened
            .page_annotation_goto3dview_actions(0)
            .expect("read cleared"),
        vec![None, None, None, None]
    );
    let annot = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("cleared link object");
    let dict = annot.as_dict().expect("dict");
    assert!(dict.get(b"A").is_none());
    assert!(dict.get(b"Dest").is_none());
    assert!(dict.get(b"Contents").is_some());
}

#[test]
fn goto3dview_refuses_malformed_targets_and_views() {
    let bad = |annot: &str, target: &str| {
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>"
                .to_owned(),
            target.to_owned(),
            annot.to_owned(),
        ])
    };
    let cases = [
        // direct /TA instead of an indirect reference
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA << /Subtype /3D >> /V 0 >> >>",
        // /TA pointing at a non-dictionary
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA 4 0 R /V 0 >> >>",
        // /TA target is not a /3D annotation
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA 4 0 R /V 0 >> >>",
        // negative view index
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA 4 0 R /V -1 >> >>",
        // empty view name
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA 4 0 R /V () >> >>",
        // unknown view keyword
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA 4 0 R /V /X >> >>",
        // unsupported view type
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA 4 0 R /V [1 2] >> >>",
    ];
    let targets = [
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] >>",
        "42",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 100 100] >>",
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] >>",
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] >>",
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] >>",
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] >>",
    ];
    for (annot, target) in cases.iter().zip(targets) {
        let bytes = bad(annot, target);
        let document = Document::open(&bytes[..]).expect("opens");
        let result = document.page_annotation_goto3dview_actions(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {annot}, got {result:?}"
        );
    }
}

#[test]
fn goto3dview_authoring_refuses_before_mutating() {
    let fixture = author_fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let bad_target = GoTo3DView {
        annotation: ObjectId::new(6, 0),
        view: Some(GoTo3DViewTarget::Index(0)),
    };
    assert!(
        edit.set_page_annotation_goto3dview_action(0, 0, Some(&bad_target))
            .is_err()
    );
    let missing_target = GoTo3DView {
        annotation: ObjectId::new(99, 0),
        view: None,
    };
    assert!(
        edit.set_page_annotation_goto3dview_action(0, 0, Some(&missing_target))
            .is_err()
    );
    let target = ObjectId::new(4, 0);
    for view in [
        GoTo3DViewTarget::Index(-1),
        GoTo3DViewTarget::Name(String::new()),
    ] {
        let bad_view = GoTo3DView {
            annotation: target,
            view: Some(view),
        };
        assert!(
            edit.set_page_annotation_goto3dview_action(0, 1, Some(&bad_view))
                .is_err()
        );
    }
    // Annotation 3 is a /Text, not a /Link.
    let good = GoTo3DView {
        annotation: target,
        view: Some(GoTo3DViewTarget::Index(0)),
    };
    assert!(
        edit.set_page_annotation_goto3dview_action(0, 3, Some(&good))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_goto3dview_action(0, 9, Some(&good))
            .is_err()
    );
    // None of the refusals mutated the link: it still has no /A.
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_goto3dview_actions(0)
            .expect("read"),
        vec![None, None, Some(good), None]
    );
}

#[test]
fn goto3dview_target_annotation_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let target = format!("<< /Type /Annot /Subtype /3D /Rect [0 0 100 100]{extras} >>");
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>"
            .to_owned(),
        target,
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo3DView /TA 4 0 R /V 0 >> >>"
            .to_owned(),
    ]);
    let document = Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_goto3dview_actions(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn goto3dview_action_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let action = format!("<< /S /GoTo3DView /TA 4 0 R /V 0{extras} >>");
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /3D /Rect [0 0 100 100] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
    ]);
    let document = Document::open(&pdf[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_goto3dview_actions(0),
        Err(Error::TooMany { .. })
    ));
}
