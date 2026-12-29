//! Text annotation icon (`/Name`) and open (`/Open`) state reading and
//! authoring.

use pdf2::{
    Document, MutableDocument, Object, ObjectId, Rect, TEXT_ANNOTATION_ICONS, TextAnnotationState,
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

fn plain() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn with_default_text() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /Contents (Sticky) >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [100 10 150 60] >>".into(),
    ])
}

#[test]
fn text_annotation_states_default_to_note_and_closed() {
    let doc = Document::open(with_default_text()).expect("opens");
    let states = doc.page_text_annotation_states(0).expect("states");
    assert_eq!(
        states,
        vec![
            Some(TextAnnotationState {
                icon: String::from("Note"),
                open: false,
            }),
            None,
        ]
    );
    assert_eq!(TEXT_ANNOTATION_ICONS.len(), 7);
}

#[test]
fn authored_text_annotation_reads_default_then_custom_state_and_preserves_keys() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    let id = edit
        .add_text_annotation(
            0,
            Rect::new(20.0, 20.0, 60.0, 60.0),
            "sticky note",
            [1.0, 0.8, 0.0],
        )
        .expect("add text annotation");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_text_annotation_states(0).expect("states"),
        vec![Some(TextAnnotationState::default())]
    );
    let original = reopened
        .get_object(id)
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dict");
    let contents = original.get(b"Contents").cloned();
    let rect = original.get(b"Rect").cloned();
    let appearance = original.get(b"AP").cloned();
    assert!(contents.is_some());
    assert!(rect.is_some());
    assert!(appearance.is_some());

    let custom = TextAnnotationState {
        icon: String::from("Key"),
        open: true,
    };
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_text_annotation_state(0, 0, Some(&custom))
        .expect("set state");
    let saved = edit.save_incremental().expect("save state");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_text_annotation_states(0).expect("states"),
        vec![Some(custom)]
    );
    let updated = reopened
        .get_object(id)
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dict");
    assert_eq!(updated.get(b"Name"), Some(&Object::name("Key")));
    assert_eq!(updated.get(b"Open"), Some(&Object::Boolean(true)));
    assert_eq!(updated.get(b"Contents"), contents.as_ref());
    assert_eq!(updated.get(b"Rect"), rect.as_ref());
    assert_eq!(updated.get(b"AP"), appearance.as_ref());

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_text_annotation_state(0, 0, None)
        .expect("clear state");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_text_annotation_states(0).expect("states"),
        vec![Some(TextAnnotationState::default())]
    );
    let cleared = reopened
        .get_object(id)
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dict");
    assert!(cleared.get(b"Name").is_none());
    assert!(cleared.get(b"Open").is_none());
    assert_eq!(cleared.get(b"Contents"), contents.as_ref());
    assert_eq!(cleared.get(b"Rect"), rect.as_ref());
    assert_eq!(cleared.get(b"AP"), appearance.as_ref());
}

#[test]
fn text_annotation_state_refuses_unknown_icon_and_non_text_atomically() {
    let mut edit = MutableDocument::new(Document::open(with_default_text()).expect("opens"));
    let unknown = TextAnnotationState {
        icon: String::from("Bogus"),
        open: true,
    };
    assert!(
        edit.set_text_annotation_state(0, 0, Some(&unknown))
            .is_err()
    );
    assert!(
        edit.set_text_annotation_state(0, 1, Some(&TextAnnotationState::default()))
            .is_err()
    );
    assert!(edit.set_text_annotation_state(0, 1, None).is_err());
    assert!(
        edit.set_text_annotation_state(0, 2, Some(&TextAnnotationState::default()))
            .is_err()
    );
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_text_annotation_states(0).expect("states"),
        vec![Some(TextAnnotationState::default()), None]
    );
    let square = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("square object")
        .as_dict()
        .cloned()
        .expect("square dict");
    assert!(square.get(b"Name").is_none());
    assert!(square.get(b"Open").is_none());
}

#[test]
fn text_annotation_state_refuses_malformed_and_oversized_entries() {
    let cases = [
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /Name /Bogus >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /Name (Note) >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /Open (true) >>",
    ];
    for body in cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
            body.into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(doc.page_text_annotation_states(0).is_err(), "{body}");
    }
    let huge = format!(
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /Name /{} >>",
        "A".repeat(5000)
    );
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        huge,
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert!(doc.page_text_annotation_states(0).is_err());
}
