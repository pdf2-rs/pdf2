//! Link annotation `/PA` original URI action reading and authoring
//! (§12.5.6.5 Table 176).

use pdf2::{Document, Error, MutableDocument, Object, ObjectId};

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

fn read_pdf(entry: &str, extra: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        entry.to_owned(),
    ];
    objects.extend(extra.iter().map(|body| (*body).to_owned()));
    build_pdf(&objects)
}

fn annotated_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R 6 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] /A << /S /URI /URI (https://current.example/) >> /Contents (keep me) /Custom 42 >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [10 40 50 60] /PA << /S /URI /URI (https://non-link.example/) >> >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [10 70 50 90] /Dest [3 0 R /Fit] /Custom (dest) >>".into(),
    ])
}

#[test]
fn original_uris_read_direct_indirect_absent_null_and_non_link() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] /A << /S /URI /URI (https://current.example/) >> /PA << /S /URI /URI (https://original.example/one) >> >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [10 40 50 60] /PA 10 0 R >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [10 70 50 90] >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [10 100 50 120] /PA null >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [10 130 50 150] /PA (ignored) >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [10 160 50 180] /PA << /S /URI /URI (https://original.example/three) >> >>".into(),
        "<< /S /URI /URI 11 0 R >>".into(),
        "(https://original.example/two)".into(),
    ]);
    let document = Document::open(pdf).expect("opens");
    assert_eq!(
        document.page_link_original_uris(0).expect("uris"),
        vec![
            Some("https://original.example/one".to_owned()),
            Some("https://original.example/two".to_owned()),
            None,
            None,
            None,
            Some("https://original.example/three".to_owned()),
        ]
    );
    let annotated = Document::open(annotated_pdf()).expect("opens");
    assert_eq!(
        annotated.page_link_original_uris(0).expect("uris"),
        vec![None, None, None]
    );
}

#[test]
fn malformed_pa_actions_are_refused() {
    let long = "x".repeat(4097);
    for entry in [
        "/PA << /S /GoTo /D [3 0 R /Fit] >>".to_owned(),
        "/PA << /S /URI >>".to_owned(),
        "/PA << /URI (https://missing-s.example) >>".to_owned(),
        "/PA << /S /URI /URI /NotAString >>".to_owned(),
        "/PA (https://not-a-dict.example)".to_owned(),
        "/PA [<< /S /URI /URI (https://array.example) >>]".to_owned(),
    ] {
        let document = Document::open(read_pdf(
            &format!("<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] {entry} >>"),
            &[],
        ))
        .expect("opens");
        let error = document
            .page_link_original_uris(0)
            .expect_err("malformed /PA");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{entry}: {error:?}"
        );
    }

    let document = Document::open(read_pdf(
        &format!(
            "<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] /PA << /S /URI /URI ({long}) >> >>"
        ),
        &[],
    ))
    .expect("opens");
    assert!(matches!(
        document.page_link_original_uris(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn original_uri_round_trips_and_preserves_existing_entries() {
    let mut edit = MutableDocument::new(Document::open(annotated_pdf()).expect("opens"));
    assert_eq!(
        edit.base().page_link_original_uris(0).expect("uris"),
        vec![None, None, None]
    );
    let link_id = ObjectId::new(4, 0);
    let dest_link_id = ObjectId::new(6, 0);
    let original_a = edit
        .get_object(link_id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict")
        .get(b"A")
        .cloned();
    let original_dest = edit
        .get_object(dest_link_id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict")
        .get(b"Dest")
        .cloned();

    edit.set_page_link_original_uri(0, 0, Some("https://original.example/a"))
        .expect("sets first");
    edit.set_page_link_original_uri(0, 2, Some("https://original.example/b"))
        .expect("sets second");
    let reopened = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        reopened.page_link_original_uris(0).expect("uris"),
        vec![
            Some("https://original.example/a".to_owned()),
            None,
            Some("https://original.example/b".to_owned()),
        ]
    );
    let first = reopened
        .get_object(link_id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert_eq!(first.get(b"A"), original_a.as_ref());
    assert_eq!(first.get(b"Contents"), Some(&Object::string("keep me")));
    assert_eq!(first.get(b"Custom"), Some(&Object::Integer(42)));
    let Some(Object::Dictionary(pa)) = first.get(b"PA") else {
        panic!("PA action dict");
    };
    assert_eq!(pa.get(b"S"), Some(&Object::name("URI")));
    assert!(matches!(pa.get(b"URI"), Some(Object::String(_))));
    let second = reopened
        .get_object(dest_link_id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert_eq!(second.get(b"Dest"), original_dest.as_ref());

    let mut edit = MutableDocument::new(reopened);
    edit.set_page_link_original_uri(0, 0, Some("https://original.example/a2"))
        .expect("replaces");
    let reopened = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        reopened.page_link_original_uris(0).expect("uris")[0].as_deref(),
        Some("https://original.example/a2")
    );

    let mut edit = MutableDocument::new(reopened);
    edit.clear_page_link_original_uri(0, 0).expect("clears");
    edit.set_page_link_original_uri(0, 2, None).expect("clears");
    let reopened = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        reopened.page_link_original_uris(0).expect("uris"),
        vec![None, None, None]
    );
    let first = reopened
        .get_object(link_id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(first.get(b"PA").is_none());
    assert_eq!(first.get(b"A"), original_a.as_ref());
    let second = reopened
        .get_object(dest_link_id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(second.get(b"PA").is_none());
    assert_eq!(second.get(b"Dest"), original_dest.as_ref());
}

#[test]
fn direct_link_annotation_authoring_round_trips() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] /A << /S /URI /URI (https://current.example/) >> >>] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(pdf).expect("opens"));
    edit.set_page_link_original_uri(0, 0, Some("https://original.example/direct"))
        .expect("sets");
    let reopened = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        reopened.page_link_original_uris(0).expect("uris"),
        vec![Some("https://original.example/direct".to_owned())]
    );
    let mut edit = MutableDocument::new(reopened);
    edit.clear_page_link_original_uri(0, 0).expect("clears");
    let reopened = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        reopened.page_link_original_uris(0).expect("uris"),
        vec![None]
    );
}

#[test]
fn authoring_refusals_are_atomic() {
    let mut edit = MutableDocument::new(Document::open(annotated_pdf()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    for uri in ["", "https://bad.example/\n", "https://bad.example/\u{7f}"] {
        assert!(
            edit.set_page_link_original_uri(0, 0, Some(uri)).is_err(),
            "{uri:?}"
        );
    }
    let long = "x".repeat(4097);
    assert!(matches!(
        edit.set_page_link_original_uri(0, 0, Some(&long)),
        Err(Error::TooMany { .. })
    ));
    assert!(
        edit.set_page_link_original_uri(0, 1, Some("https://ok.example/"))
            .is_err(),
        "non-link annotation"
    );
    assert!(
        edit.set_page_link_original_uri(0, 9, Some("https://ok.example/"))
            .is_err(),
        "missing annotation"
    );
    assert!(
        edit.set_page_link_original_uri(1, 0, Some("https://ok.example/"))
            .is_err(),
        "missing page"
    );
    assert!(
        edit.clear_page_link_original_uri(0, 1).is_err(),
        "clear non-link"
    );
    assert!(
        edit.clear_page_link_original_uri(0, 9).is_err(),
        "clear missing"
    );
    assert!(edit.changes().is_empty(), "refusals add no objects");
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn empty_and_control_original_uris_are_refused_when_reading() {
    for entry in [
        "<< /S /URI /URI () >>",
        "<< /S /URI /URI <6261640A757269> >>",
    ] {
        let document = Document::open(read_pdf(
            &format!("<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] /PA {entry} >>"),
            &[],
        ))
        .expect("opens");
        let error = document
            .page_link_original_uris(0)
            .expect_err("empty or control URI refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{entry}: {error:?}"
        );
    }
}
