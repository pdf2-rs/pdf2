//! Stamp annotation reading and `/Name` and `/IT` authoring (§12.5.6.12).

use pdf2::{
    Document, Error, MutableDocument, Object, ObjectId, Rect, STAMP_INTENTS, StampAnnotation,
};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn blank_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    ])
}

fn annotated(annotations: &[&str]) -> Document {
    let refs: Vec<String> = (0..annotations.len())
        .map(|index| format!("{} 0 R", index + 4))
        .collect();
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [{}] >>",
        refs.join(" ")
    );
    let mut objects: Vec<&str> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &page,
    ];
    objects.extend_from_slice(annotations);
    Document::open(&pdf(&objects)[..]).expect("opens")
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn stamp_annotations_read_name_intent_contents_and_separate_non_stamp() {
    let document = annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [10 20 90 50] /Name /Approved \
         /IT /StampSnapshot /Contents (Signed off) >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [30 40 130 80] /Name (CustomStamp) >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [1 2 3 4] /Name null /IT null >>",
    ]);
    let stamps = document.stamp_annotations(0).expect("stamps read");
    assert_eq!(
        stamps,
        vec![
            StampAnnotation {
                id: Some(ObjectId::new(5, 0)),
                rect: Rect::new(10.0, 20.0, 90.0, 50.0),
                name: Some(String::from("Approved")),
                intent: Some(String::from("StampSnapshot")),
                contents: Some(String::from("Signed off")),
            },
            StampAnnotation {
                id: Some(ObjectId::new(6, 0)),
                rect: Rect::new(30.0, 40.0, 130.0, 80.0),
                name: Some(String::from("CustomStamp")),
                intent: None,
                contents: None,
            },
            StampAnnotation {
                id: Some(ObjectId::new(7, 0)),
                rect: Rect::new(1.0, 2.0, 3.0, 4.0),
                name: None,
                intent: None,
                contents: None,
            },
        ]
    );
    assert!(document.stamp_annotations(9).is_err());
    assert_eq!(STAMP_INTENTS, ["Stamp", "StampSnapshot", "StampImage"]);
}

#[test]
fn stamp_annotations_refuse_malformed_types_and_overlong_names() {
    for annotation in [
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Name 5 >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Name [1 2] >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Name true >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /IT (Stamp) >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /IT /Stamp",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /IT 3 >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /IT false >>",
    ] {
        let document = annotated(&[annotation]);
        let result = document.stamp_annotations(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{annotation}: {result:?}"
        );
    }
    let long_string = format!(
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Name ({}) >>",
        "x".repeat(5000)
    );
    let long_name = format!(
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /IT /{} >>",
        "x".repeat(5000)
    );
    for annotation in [long_string.as_str(), long_name.as_str()] {
        let document = annotated(&[annotation]);
        let result = document.stamp_annotations(0);
        assert!(
            matches!(result, Err(Error::TooMany { .. })),
            "{annotation}: {result:?}"
        );
    }
}

#[test]
fn stamp_name_and_intent_authoring_round_trips_through_save_incremental() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("opens"));
    let id = edit
        .add_stamp_annotation(
            0,
            Rect::new(10.0, 20.0, 90.0, 50.0),
            "Approved",
            Some("Signed off"),
            [0.8, 0.0, 0.0],
        )
        .expect("adds stamp");
    let document = reopened(edit);
    let stamps = document.stamp_annotations(0).expect("reads");
    assert_eq!(
        stamps,
        vec![StampAnnotation {
            id: Some(id),
            rect: Rect::new(10.0, 20.0, 90.0, 50.0),
            name: Some(String::from("Approved")),
            intent: None,
            contents: Some(String::from("Signed off")),
        }]
    );

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_stamp_name(0, 0, Some("Draft"))
        .expect("sets name");
    edit.set_page_annotation_stamp_intent(0, 0, Some("StampImage"))
        .expect("sets intent");
    let document = reopened(edit);
    let stamps = document.stamp_annotations(0).expect("reads");
    assert_eq!(stamps[0].name.as_deref(), Some("Draft"));
    assert_eq!(stamps[0].intent.as_deref(), Some("StampImage"));
    assert_eq!(stamps[0].contents.as_deref(), Some("Signed off"));
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("stamp dictionary");
    };
    assert_eq!(
        dict.get(b"Name").and_then(Object::as_name),
        Some(b"Draft".as_slice())
    );
    assert_eq!(
        dict.get(b"IT").and_then(Object::as_name),
        Some(b"StampImage".as_slice())
    );
    assert!(
        dict.contains_key(b"AP"),
        "generated appearance is preserved"
    );

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_stamp_name(0, 0, None)
        .expect("clears name");
    edit.set_page_annotation_stamp_intent(0, 0, None)
        .expect("clears intent");
    let document = reopened(edit);
    let stamps = document.stamp_annotations(0).expect("reads");
    assert_eq!(stamps[0].name, None);
    assert_eq!(stamps[0].intent, None);
    assert_eq!(stamps[0].contents.as_deref(), Some("Signed off"));
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("stamp dictionary");
    };
    assert!(!dict.contains_key(b"Name"), "cleared /Name is removed");
    assert!(!dict.contains_key(b"IT"), "cleared /IT is removed");
    assert!(dict.contains_key(b"Contents"), "unrelated keys survive");
}

#[test]
fn stamp_authoring_targets_only_stamp_annotations_and_validates_before_mutating() {
    let mut edit = MutableDocument::new(annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [10 20 90 50] /Name /Approved >>",
    ]));
    assert!(
        edit.set_page_annotation_stamp_name(0, 0, Some("Draft"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_stamp_intent(0, 0, Some("Stamp"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_stamp_name(0, 9, Some("Draft"))
            .is_err()
    );
    assert!(edit.set_page_annotation_stamp_intent(0, 9, None).is_err());
    assert!(edit.changes().is_empty(), "refusals left no changes");

    for name in ["", "bad\nname", "bad\u{7f}name", &"x".repeat(65)] {
        assert!(
            edit.set_page_annotation_stamp_name(0, 1, Some(name))
                .is_err(),
            "name {name:?} refused"
        );
    }
    for intent in ["Draft", "stamp", "", "StampImage\n"] {
        assert!(
            edit.set_page_annotation_stamp_intent(0, 1, Some(intent))
                .is_err(),
            "intent {intent:?} refused"
        );
    }
    assert!(edit.changes().is_empty(), "refusals left no changes");

    let longest = "x".repeat(64);
    edit.set_page_annotation_stamp_name(0, 1, Some(&longest))
        .expect("64-byte name accepted");
    for intent in ["Stamp", "StampSnapshot", "StampImage"] {
        edit.set_page_annotation_stamp_intent(0, 1, Some(intent))
            .expect("standard intent accepted");
    }
    edit.set_page_annotation_stamp_intent(0, 1, None)
        .expect("clears intent");
    let document = reopened(edit);
    let stamps = document.stamp_annotations(0).expect("reads");
    assert_eq!(stamps.len(), 1);
    assert_eq!(stamps[0].name.as_deref(), Some(longest.as_str()));
    assert_eq!(stamps[0].intent, None);
}

#[test]
fn unknown_stamp_intent_is_refused_when_reading() {
    let document = annotated(&["<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /IT /Custom >>"]);
    let error = document
        .stamp_annotations(0)
        .expect_err("unknown stamp intent refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}
