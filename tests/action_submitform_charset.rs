//! Reading and authoring `/SubmitForm` actions with the PDF 2.0 `/CharSet`
//! entry (§12.7.6.2, Tables 239 and 240).

use pdf2::{
    Document, Error, MAX_SUBMIT_FORM_CHARSET_BYTES, MutableDocument, Object, PdfString,
    SubmitFormAction,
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

fn text_of(value: &Object) -> Option<String> {
    value.as_string().map(PdfString::text_value)
}

// Objects: 1 catalog, 2 pages, 3 page, 4 link SubmitForm with /CharSet and a
// field reference, 5 link SubmitForm without /CharSet, 6 URI link, 7 link
// without an action, 8 text annotation, 9 form field, 10 AcroForm.
fn read_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 10 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A << /S /SubmitForm /F (https://example.test/submit) /Fields [9 0 R (Other)] /Flags 5 /CharSet (utf-8) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 0 40 20] /A << /S /SubmitForm /F (https://example.test/plain) /Next << /S /URI /URI (https://next.example) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [40 0 60 20] /A << /S /URI /URI (https://other.example) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [60 0 80 20] >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [80 0 100 20] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 120 40] /P 3 0 R >>".to_owned(),
        "<< /Fields [9 0 R] >>".to_owned(),
    ])
}

fn author_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /Contents (keep) /A << /S /SubmitForm /F (https://old.example) /Fields [(Old)] /Flags 1 /CharSet (utf-8) /Keep (old) /Next << /S /URI /URI (https://next.example) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 0 40 20] /A << /S /URI /URI (https://old.example) /Keep (uri) /Next << /S /URI /URI (https://next2.example) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [40 0 60 20] >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [60 0 80 20] >>".to_owned(),
    ])
}

#[test]
fn reads_submit_form_actions_with_and_without_charset() {
    let bytes = read_fixture();
    let document = Document::open(&bytes[..]).expect("opens");
    let actions = document
        .page_annotation_submit_form_actions(0)
        .expect("submit form actions");
    assert_eq!(actions.len(), 5);
    assert_eq!(
        actions[0],
        Some(SubmitFormAction {
            file: "https://example.test/submit".to_owned(),
            fields: vec!["Name".to_owned(), "Other".to_owned()],
            flags: 5,
            charset: Some("utf-8".to_owned()),
        })
    );
    assert_eq!(
        actions[1],
        Some(SubmitFormAction {
            file: "https://example.test/plain".to_owned(),
            fields: Vec::new(),
            flags: 0,
            charset: None,
        })
    );
    assert_eq!(actions[2], None);
    assert_eq!(actions[3], None);
    assert_eq!(actions[4], None);
}

#[test]
fn refuses_malformed_charset_and_absent_is_none() {
    let with_charset = |entry: &str| {
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A << /S /SubmitForm /F (https://example.test) {entry} >> >>"
            ),
        ])
    };
    let malformed = [
        "/CharSet 42",
        "/CharSet /utf-8",
        "/CharSet ()",
        "/CharSet (caf\\351)",
        "/CharSet <FEFF4E2D6587>",
    ];
    for entry in malformed {
        let bytes = with_charset(entry);
        let document = Document::open(&bytes[..]).expect("opens");
        let result = document.page_annotation_submit_form_actions(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {entry}, got {result:?}"
        );
    }
    let overlong = format!(
        "/CharSet ({})",
        "a".repeat(MAX_SUBMIT_FORM_CHARSET_BYTES + 1)
    );
    let bytes = with_charset(&overlong);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_submit_form_actions(0),
        Err(Error::TooMany { .. })
    ));
    let bytes = with_charset("/CharSet null");
    let document = Document::open(&bytes[..]).expect("opens");
    let action = document
        .page_annotation_submit_form_actions(0)
        .expect("null charset is absent")
        .into_iter()
        .next()
        .flatten()
        .expect("submit form action");
    assert_eq!(action.charset, None);
}

#[test]
fn authors_updates_and_clears_charset_preserving_other_keys() {
    let fixture = author_fixture();
    let action = SubmitFormAction {
        file: "https://example.test/submit".to_owned(),
        fields: vec!["Name".to_owned(), "Other".to_owned()],
        flags: 5,
        charset: Some("utf-8".to_owned()),
    };
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    for annotation_index in 0..3 {
        edit.set_page_annotation_submit_form_action(0, annotation_index, Some(&action))
            .expect("sets submit form action");
    }
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_submit_form_actions(0)
        .expect("reads saved actions");
    assert_eq!(actions[0], Some(action.clone()));
    assert_eq!(actions[1], Some(action.clone()));
    assert_eq!(actions[2], Some(action.clone()));
    assert_eq!(actions[3], None);

    // Existing annotation and action keys, including /Next, are preserved.
    let link = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("link");
    let link = link.as_dict().expect("link dict");
    assert_eq!(
        link.get(b"Contents").and_then(text_of),
        Some("keep".to_owned())
    );
    let action_dict = link
        .get(b"A")
        .and_then(Object::as_dict)
        .expect("action dict");
    assert_eq!(
        action_dict.get(b"Keep").and_then(text_of),
        Some("old".to_owned())
    );
    assert!(action_dict.get(b"Next").is_some());
    assert_eq!(
        action_dict.get(b"CharSet").and_then(text_of),
        Some("utf-8".to_owned())
    );
    let uri_link = reopened
        .get_object(pdf2::ObjectId::new(5, 0))
        .expect("uri link");
    let uri_action = uri_link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(Object::as_dict)
        .expect("uri action dict");
    assert_eq!(
        uri_action.get(b"URI").and_then(text_of),
        Some("https://old.example".to_owned())
    );
    assert_eq!(
        uri_action.get(b"Keep").and_then(text_of),
        Some("uri".to_owned())
    );
    assert!(uri_action.get(b"Next").is_some());

    // Setting without /CharSet clears only that entry.
    let no_charset = SubmitFormAction {
        charset: None,
        ..action.clone()
    };
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    for annotation_index in 0..2 {
        edit.set_page_annotation_submit_form_action(0, annotation_index, Some(&no_charset))
            .expect("clears charset");
    }
    let saved = edit.save_incremental().expect("saves cleared charset");
    let reopened = Document::open(&saved[..]).expect("reopens cleared charset");
    let actions = reopened
        .page_annotation_submit_form_actions(0)
        .expect("reads cleared charset actions");
    assert_eq!(actions[0], Some(no_charset.clone()));
    assert_eq!(actions[1], Some(no_charset));
    assert_eq!(actions[2], Some(action));
    let link = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("link");
    let action_dict = link
        .as_dict()
        .and_then(|dict| dict.get(b"A"))
        .and_then(Object::as_dict)
        .expect("action dict");
    assert!(action_dict.get(b"CharSet").is_none());
    assert!(action_dict.get(b"Next").is_some());
    assert_eq!(
        action_dict.get(b"Keep").and_then(text_of),
        Some("old".to_owned())
    );

    // Clearing the action removes only /A and preserves annotation keys.
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    for annotation_index in 0..2 {
        edit.set_page_annotation_submit_form_action(0, annotation_index, None)
            .expect("clears action");
    }
    let saved = edit.save_incremental().expect("saves cleared action");
    let reopened = Document::open(&saved[..]).expect("reopens cleared action");
    let actions = reopened
        .page_annotation_submit_form_actions(0)
        .expect("reads cleared actions");
    assert_eq!(actions[0], None);
    assert_eq!(actions[1], None);
    assert!(actions[2].is_some());
    let link = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("link");
    let link = link.as_dict().expect("link dict");
    assert!(link.get(b"A").is_none());
    assert_eq!(
        link.get(b"Contents").and_then(text_of),
        Some("keep".to_owned())
    );
}

#[test]
fn authoring_refuses_bad_inputs_before_mutating() {
    let fixture = author_fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let valid = SubmitFormAction {
        file: "https://example.test/submit".to_owned(),
        fields: vec!["Name".to_owned()],
        flags: 1,
        charset: Some("utf-8".to_owned()),
    };
    let cases = [
        SubmitFormAction {
            file: String::new(),
            ..valid.clone()
        },
        SubmitFormAction {
            flags: 1 << 12,
            ..valid.clone()
        },
        SubmitFormAction {
            charset: Some("caf\u{e9}".to_owned()),
            ..valid.clone()
        },
        SubmitFormAction {
            charset: Some(String::new()),
            ..valid.clone()
        },
        SubmitFormAction {
            charset: Some("a".repeat(MAX_SUBMIT_FORM_CHARSET_BYTES + 1)),
            ..valid.clone()
        },
    ];
    for action in &cases {
        assert!(
            edit.set_page_annotation_submit_form_action(0, 0, Some(action))
                .is_err()
        );
    }
    // Index 3 is a /Text annotation, not a /Link.
    assert!(
        edit.set_page_annotation_submit_form_action(0, 3, Some(&valid))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_submit_form_action(0, 9, Some(&valid))
            .is_err()
    );
    let saved = edit.save_incremental().expect("saves refusals");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_submit_form_actions(0)
        .expect("reads unchanged actions");
    assert_eq!(
        actions[0],
        Some(SubmitFormAction {
            file: "https://old.example".to_owned(),
            fields: vec!["Old".to_owned()],
            flags: 1,
            charset: Some("utf-8".to_owned()),
        })
    );
}
