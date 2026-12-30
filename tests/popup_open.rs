//! Popup annotation `/Open` flag: reading, authoring, clearing and refusals.

use pdf2::{Document, Error, MutableDocument, Object, Rect};

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 320] /Resources << >> >>".into(),
    ])
}

fn blank_edit() -> MutableDocument {
    MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf opens"))
}

#[test]
fn absent_open_reads_none_and_round_trips() {
    let mut edit = blank_edit();
    edit.add_square_annotation(
        0,
        Rect::new(10.0, 10.0, 60.0, 60.0),
        [1.0, 0.0, 0.0],
        None,
        1.0,
    )
    .expect("square parent");
    let popup = edit
        .add_popup_annotation(0, 0, Rect::new(70.0, 10.0, 190.0, 80.0), true)
        .expect("popup");
    let saved = edit.save_incremental().expect("save");
    let doc = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        doc.page_popup_open_states(0).expect("states"),
        vec![None, Some(true)]
    );

    let mut edit = MutableDocument::new(doc);
    edit.set_page_annotation_popup_open(0, 1, None)
        .expect("clear");
    let saved = edit.save_incremental().expect("save cleared");
    let doc = Document::open(&saved[..]).expect("reopen cleared");
    assert_eq!(
        doc.page_popup_open_states(0).expect("states"),
        vec![None, None]
    );
    let popup_dict = doc
        .get_object(popup)
        .expect("popup")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(!popup_dict.contains_key(b"Open"));
    assert!(popup_dict.contains_key(b"Parent"), "parent link preserved");
}

#[test]
fn set_and_clear_open_preserves_links() {
    let mut edit = blank_edit();
    edit.add_square_annotation(
        0,
        Rect::new(10.0, 10.0, 60.0, 60.0),
        [1.0, 0.0, 0.0],
        None,
        1.0,
    )
    .expect("parent");
    let popup = edit
        .add_popup_annotation(0, 0, Rect::new(70.0, 10.0, 190.0, 80.0), false)
        .expect("popup");
    edit.set_page_annotation_popup_open(0, 1, Some(true))
        .expect("set true");
    let saved = edit.save_incremental().expect("save");
    let doc = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        doc.page_popup_open_states(0).expect("states"),
        vec![None, Some(true)]
    );
    let popup_dict = doc
        .get_object(popup)
        .expect("popup")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(matches!(
        popup_dict.get(b"Open"),
        Some(Object::Boolean(true))
    ));
    assert!(popup_dict.contains_key(b"Parent"));

    let mut edit = MutableDocument::new(doc);
    edit.set_page_annotation_popup_open(0, 1, None)
        .expect("clear");
    edit.set_page_annotation_popup_open(0, 1, Some(false))
        .expect("set false");
    let saved = edit.save_incremental().expect("save");
    let doc = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        doc.page_popup_open_states(0).expect("states"),
        vec![None, Some(false)]
    );
}

#[test]
fn non_popup_target_is_refused() {
    let mut edit = blank_edit();
    edit.add_square_annotation(
        0,
        Rect::new(10.0, 10.0, 60.0, 60.0),
        [1.0, 0.0, 0.0],
        None,
        1.0,
    )
    .expect("parent");
    edit.add_popup_annotation(0, 0, Rect::new(70.0, 10.0, 190.0, 80.0), true)
        .expect("popup");
    assert!(
        edit.set_page_annotation_popup_open(0, 0, Some(true))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_popup_open(0, 5, Some(true))
            .is_err()
    );
    let saved = edit.save_incremental().expect("save");
    let doc = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        doc.page_popup_open_states(0).expect("states"),
        vec![None, Some(true)]
    );
}

#[test]
fn malformed_open_is_refused() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 320] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Popup /Rect [0 0 10 10] /Open /Yes >>".into(),
    ]);
    let doc = Document::open(&pdf[..]).expect("open");
    assert!(matches!(
        doc.page_popup_open_states(0),
        Err(Error::Malformed { .. })
    ));
}
