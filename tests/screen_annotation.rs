//! Library tests for Screen annotation reading and authoring (§12.5.6.17,
//! Table 190).

use pdf2::{Document, Error, MutableDocument, Object, ObjectId, Rect};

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

fn blank_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn blank_edit() -> MutableDocument {
    MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf opens"))
}

fn screen_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Screen /Rect [10 20 110 90] \
         /T (Presenter) /Contents (Show slide) /F 4 >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [120 120 140 140] \
         /T (not a screen) /Contents (skip) >>"
            .into(),
        "<< /Type /Annot /Subtype /Screen /Rect [150 150 250 220] \
         /T null /Contents null >>"
            .into(),
    ])
}

#[test]
fn reads_screen_annotations_in_annots_order() {
    let doc = Document::open(screen_fixture()).expect("opens");
    let screens = doc.screen_annotations(0).expect("screen annotations");
    assert_eq!(screens.len(), 2);
    assert_eq!(screens[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(screens[0].rect, Rect::new(10.0, 20.0, 110.0, 90.0));
    assert_eq!(screens[0].title.as_deref(), Some("Presenter"));
    assert_eq!(screens[0].contents.as_deref(), Some("Show slide"));
    assert_eq!(screens[0].flags, 4);

    assert_eq!(screens[1].id, Some(ObjectId::new(6, 0)));
    assert_eq!(screens[1].rect, Rect::new(150.0, 150.0, 250.0, 220.0));
    assert_eq!(screens[1].title, None);
    assert_eq!(screens[1].contents, None);
    assert_eq!(screens[1].flags, 0);
}

#[test]
fn authored_screen_annotation_round_trips_with_empty_form_appearance() {
    let mut edit = blank_edit();
    let id = edit
        .add_screen_annotation(
            0,
            Rect::new(10.0, 20.0, 110.0, 90.0),
            Some("Presenter"),
            Some("Ready"),
        )
        .expect("add screen");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let screens = document.screen_annotations(0).expect("read screens");
    assert_eq!(
        screens,
        vec![pdf2::ScreenAnnotation {
            id: Some(id),
            rect: Rect::new(10.0, 20.0, 110.0, 90.0),
            title: Some("Presenter".into()),
            contents: Some("Ready".into()),
            flags: 0,
        }]
    );
    let dict = document
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("annotation dictionary");
    assert_eq!(
        dict.get(b"Subtype").and_then(Object::as_name),
        Some(&b"Screen"[..])
    );
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(&b"Annot"[..])
    );
    assert_eq!(dict.get(b"F").and_then(Object::as_integer), Some(0));
    let ap = dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP dictionary");
    let normal = ap
        .get(b"N")
        .and_then(Object::as_reference)
        .expect("/AP /N reference");
    let appearance_object = document.get_object(normal).expect("appearance object");
    let appearance = appearance_object.as_stream().expect("appearance stream");
    assert_eq!(
        appearance.dict().get(b"Subtype").and_then(Object::as_name),
        Some(&b"Form"[..])
    );
    let bbox: Vec<f64> = appearance
        .dict()
        .get(b"BBox")
        .and_then(Object::as_array)
        .expect("/BBox array")
        .iter()
        .map(|item| item.as_real().expect("number"))
        .collect();
    assert_eq!(bbox, vec![0.0, 0.0, 100.0, 70.0]);
    assert!(appearance.data().is_empty(), "empty form content");
}

#[test]
fn screen_setters_round_trip_clear_and_preserve_other_keys() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Screen /Rect [10 20 110 90] \
         /T (Old) /Contents (Old body) /F 4 /NM (unique) /Custom 7 >>"
            .into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(pdf).expect("opens"));
    edit.set_screen_annotation_title(0, 0, Some("New"))
        .expect("set title");
    edit.set_screen_annotation_contents(0, 0, None)
        .expect("clear contents");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    let screens = document.screen_annotations(0).expect("read screens");
    assert_eq!(screens.len(), 1);
    assert_eq!(screens[0].title.as_deref(), Some("New"));
    assert_eq!(screens[0].contents, None);
    assert_eq!(screens[0].flags, 4);
    let id = screens[0].id.expect("indirect");
    let dict = document.get_object(id).expect("object");
    let dict = dict.as_dict().expect("dict");
    assert!(dict.get(b"Contents").is_none(), "cleared /Contents removed");
    assert!(dict.contains_key(b"NM"));
    assert!(dict.contains_key(b"Custom"));

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_screen_annotation_title(0, 0, None)
        .expect("clear title");
    let saved = edit.save_incremental().expect("save2");
    let document = Document::open(&saved[..]).expect("reopen2");
    let screens = document.screen_annotations(0).expect("read screens");
    assert_eq!(screens[0].title, None);
    let id = screens[0].id.expect("indirect");
    let dict = document
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(!dict.contains_key(b"T"), "cleared /T removed");
    assert!(dict.contains_key(b"Custom"), "unrelated keys preserved");
}

#[test]
fn malformed_screen_entries_are_rejected() {
    let cases = [
        "/Rect [10 20 30]",
        "/Rect [10 20 110 90] /T 5",
        "/Rect [10 20 110 90] /Contents [1]",
        "/Rect [10 20 110 90] /F (yes)",
    ];
    for suffix in cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Annots [4 0 R] >>"
                .into(),
            format!("<< /Type /Annot /Subtype /Screen {suffix} >>"),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.screen_annotations(0).is_err(),
            "suffix {suffix} must be refused"
        );
    }
    let long = "a".repeat(4097);
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R] >>"
            .into(),
        format!("<< /Type /Annot /Subtype /Screen /Rect [10 20 110 90] /T ({long}) >>"),
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert!(matches!(
        doc.screen_annotations(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn invalid_screen_authoring_is_rejected_without_changes() {
    let mut edit = blank_edit();
    let before = edit.changes().len();
    let next = edit.next_object();
    assert!(
        edit.add_screen_annotation(
            0,
            Rect {
                x0: f64::NAN,
                y0: 0.0,
                x1: 10.0,
                y1: 10.0,
            },
            None,
            None,
        )
        .is_err()
    );
    assert!(
        edit.add_screen_annotation(0, Rect::new(10.0, 10.0, 10.0, 20.0), None, None)
            .is_err()
    );
    let long = "x".repeat(4097);
    assert!(matches!(
        edit.add_screen_annotation(0, Rect::new(10.0, 10.0, 20.0, 20.0), Some(&long), None,),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        edit.add_screen_annotation(0, Rect::new(10.0, 10.0, 20.0, 20.0), None, Some(&long),),
        Err(Error::TooMany { .. })
    ));
    assert!(
        edit.add_screen_annotation(7, Rect::new(10.0, 10.0, 20.0, 20.0), None, None)
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "refusals add no objects");
    assert_eq!(edit.next_object(), next, "refusals consume no object ids");

    let mut edit = blank_edit();
    edit.add_highlight_annotation(0, Rect::new(10.0, 10.0, 60.0, 40.0), [1.0, 0.0, 0.0], None)
        .expect("highlight");
    let before = edit.changes().len();
    assert!(edit.set_screen_annotation_title(0, 0, Some("T")).is_err());
    assert!(
        edit.set_screen_annotation_contents(0, 0, Some("C"))
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "non-Screen edit refused");
}
