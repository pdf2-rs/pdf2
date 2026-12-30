//! Popup annotation creation: reciprocal links, `/Open`, refusals and atomic
//! rollback.

use pdf2::{Dictionary, Document, Error, MutableDocument, Object, ObjectId, Rect};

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

fn dict_of(document: &Document, id: ObjectId) -> Dictionary {
    document
        .get_object(id)
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation is a dictionary")
}

fn array_numbers(value: &Object) -> Vec<f64> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|item| item.as_real().expect("number"))
        .collect()
}

fn add_parent(edit: &mut MutableDocument) -> ObjectId {
    edit.add_square_annotation(
        0,
        Rect::new(10.0, 10.0, 60.0, 60.0),
        [1.0, 0.0, 0.0],
        None,
        1.0,
    )
    .expect("square parent")
}

#[test]
fn add_popup_links_parent_and_child_and_round_trips() {
    let mut edit = blank_edit();
    let parent = add_parent(&mut edit);
    let popup = edit
        .add_popup_annotation(0, 0, Rect::new(70.0, 10.0, 190.0, 80.0), true)
        .expect("popup");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");

    let popups = reopened.page_annotation_popups(0).expect("popups");
    assert_eq!(popups.len(), 2);
    let parent_links = popups[0].as_ref().expect("parent carries /Popup");
    assert_eq!(parent_links.popup, Some(popup));
    assert_eq!(parent_links.popup_index, Some(1));
    assert_eq!(parent_links.parent, None);
    let popup_links = popups[1].as_ref().expect("popup carries /Parent");
    assert_eq!(popup_links.parent, Some(parent));
    assert_eq!(popup_links.parent_index, Some(0));
    assert_eq!(popup_links.popup, None);

    let popup_dict = dict_of(&reopened, popup);
    assert_eq!(popup_dict.get(b"Type"), Some(&Object::name("Annot")));
    assert_eq!(popup_dict.get(b"Subtype"), Some(&Object::name("Popup")));
    assert_eq!(popup_dict.get(b"Parent"), Some(&Object::Reference(parent)));
    assert_eq!(popup_dict.get(b"Open"), Some(&Object::Boolean(true)));
    assert_eq!(
        array_numbers(popup_dict.get(b"Rect").expect("/Rect")),
        vec![70.0, 10.0, 190.0, 80.0]
    );

    let parent_dict = dict_of(&reopened, parent);
    assert_eq!(parent_dict.get(b"Subtype"), Some(&Object::name("Square")));
    assert_eq!(parent_dict.get(b"Popup"), Some(&Object::Reference(popup)));
}

#[test]
fn add_popup_writes_closed_open_state() {
    let mut edit = blank_edit();
    let _parent = add_parent(&mut edit);
    let popup = edit
        .add_popup_annotation(0, 0, Rect::new(70.0, 10.0, 190.0, 80.0), false)
        .expect("popup");
    let dict = edit
        .get_object(popup)
        .expect("popup object")
        .as_dict()
        .cloned()
        .expect("popup dictionary");
    assert_eq!(dict.get(b"Open"), Some(&Object::Boolean(false)));
}

#[test]
fn add_popup_refusals_leave_the_document_unchanged() {
    let mut edit = blank_edit();
    let parent = add_parent(&mut edit);
    let popup = edit
        .add_popup_annotation(0, 0, Rect::new(70.0, 10.0, 190.0, 80.0), true)
        .expect("popup");
    let objects_before = edit.next_object();
    let rect = Rect::new(70.0, 10.0, 190.0, 80.0);

    let error = edit
        .add_popup_annotation(0, 0, rect, true)
        .expect_err("a parent with /Popup refuses another");
    assert!(matches!(error, Error::Form { .. }), "{error:?}");

    let error = edit
        .add_popup_annotation(0, 1, rect, true)
        .expect_err("a Popup cannot parent another popup");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let error = edit
        .add_popup_annotation(0, 2, rect, true)
        .expect_err("the popup's own future index is out of range");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let error = edit
        .add_popup_annotation(0, 99, rect, true)
        .expect_err("a parent past the last annotation is refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let error = edit
        .add_popup_annotation(1, 0, rect, true)
        .expect_err("a page past the last page is refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    for invalid in [
        Rect::new(f64::NAN, 10.0, 190.0, 80.0),
        Rect::new(70.0, 10.0, f64::INFINITY, 80.0),
        Rect::new(70.0, 10.0, 70.0, 80.0),
        Rect::new(70.0, 10.0, 190.0, 10.0),
    ] {
        let error = edit
            .add_popup_annotation(0, 0, invalid, true)
            .expect_err("an invalid rectangle is refused");
        assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    }

    assert_eq!(edit.next_object(), objects_before);
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let popups = reopened.page_annotation_popups(0).expect("popups");
    assert_eq!(popups.len(), 2);
    assert_eq!(
        popups[0].as_ref().and_then(|links| links.popup),
        Some(popup)
    );
    assert_eq!(
        popups[1].as_ref().and_then(|links| links.parent),
        Some(parent)
    );
}

#[test]
fn add_popup_refuses_a_direct_parent() {
    let bytes = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 320] \
         /Annots [<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] >>] >>"
            .into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let error = edit
        .add_popup_annotation(0, 0, Rect::new(70.0, 10.0, 190.0, 80.0), true)
        .expect_err("a direct parent has no object id to link");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert_eq!(edit.next_object(), 4);
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.page_annotation_count(0).expect("count"), 1);
}

#[test]
fn set_popup_refuses_duplicate_anno_entries_naming_one_popup() {
    let bytes = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 320] \
         /Annots [4 0 R 4 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Popup /Rect [10 10 60 60] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let before = edit.save_incremental().expect("save");
    let error = edit
        .set_page_annotation_popup(0, 0, 1)
        .expect_err("one Popup object cannot be its own parent");
    assert_eq!(
        error.to_string(),
        "malformed an annotation cannot be its own popup"
    );
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert_eq!(edit.save_incremental().expect("save"), before);
    let dict = edit
        .get_object(ObjectId::new(4, 0))
        .expect("popup object")
        .as_dict()
        .cloned()
        .expect("popup dictionary");
    assert_eq!(dict.get(b"Popup"), None);
    assert_eq!(dict.get(b"Parent"), None);
}

#[test]
fn add_popup_links_an_existing_square_in_the_defaults_fixture() {
    let bytes = include_bytes!("fixtures/annotation-defaults.pdf");
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("fixture opens"));
    let popup = edit
        .add_popup_annotation(0, 1, Rect::new(150.0, 70.0, 260.0, 110.0), true)
        .expect("popup");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let popups = reopened.page_annotation_popups(0).expect("popups");
    let parent_links = popups[1].as_ref().expect("the square carries /Popup");
    assert_eq!(parent_links.popup, Some(popup));
    assert_eq!(parent_links.popup_index, Some(popups.len() - 1));
    let popup_links = popups
        .last()
        .expect("appended popup")
        .as_ref()
        .expect("popup carries /Parent");
    assert_eq!(popup_links.parent_index, Some(1));
    assert!(popup_links.parent.is_some());
    assert_eq!(
        dict_of(&reopened, popup).get(b"Open"),
        Some(&Object::Boolean(true))
    );
}
