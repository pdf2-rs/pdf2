//! Editing a document near the top of the u32 object-number space is bounded.

use pdf2::{Document, Error, MutableDocument, Object, ObjectId};

fn pdf_with(xref_tail: &str, size: i64) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ]
    .iter()
    .enumerate()
    {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(xref_tail.as_bytes());
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn assert_exhausted(result: pdf2::Result<ObjectId>) {
    match result {
        Err(Error::TooMany {
            what: "object numbers",
            limit,
        }) if limit == u32::MAX as usize => {}
        other => panic!("expected object number exhaustion, got {other:?}"),
    }
}

#[test]
fn an_xref_entry_at_the_highest_object_number_does_not_overflow_the_editor() {
    let bytes = pdf_with("4294967295 1\n0000000000 00001 f \n", 4_294_967_296);
    let document = Document::open(bytes).expect("opens");
    let mut edit = MutableDocument::new(document);
    assert_eq!(edit.next_object(), u32::MAX);
    assert_exhausted(edit.try_add_object(Object::Null));
    assert!(matches!(
        edit.add_page(b"BT ET"),
        Err(Error::TooMany {
            what: "object numbers",
            ..
        })
    ));
    assert!(edit.changes().is_empty());

    // Updating an existing object still works, and the saved trailer keeps
    // /Size large enough to cover the base's highest object number.
    edit.set_page_rotation(0, 90).expect("rotate");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.trailer().get(b"Size"),
        Some(&Object::Integer(4_294_967_296))
    );
}

#[test]
fn size_past_u32_exhausts_object_numbers_without_wrapping() {
    let bytes = pdf_with("", 4_294_967_296);
    let document = Document::open(bytes).expect("opens");
    let mut edit = MutableDocument::new(document);
    assert_exhausted(edit.add_page(b"BT ET"));
    assert!(edit.changes().is_empty());
}

#[test]
fn the_last_addressable_object_number_is_used_once() {
    let bytes = pdf_with("", 4_294_967_295);
    let document = Document::open(bytes).expect("opens");
    let mut edit = MutableDocument::new(document);
    let last = edit
        .try_add_object(Object::Integer(7))
        .expect("the last number is available");
    assert_eq!(last.number, u32::MAX);
    assert_exhausted(edit.try_add_object(Object::Null));
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .get_object_by_number(u32::MAX)
            .expect("last object"),
        Object::Integer(7)
    );
}
