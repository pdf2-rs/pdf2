use pdf2::{Document, Object};

#[test]
fn repaired_xref_with_the_highest_object_number_does_not_overflow() {
    // Recovery synthesises /Size = highest object number + 1. A crafted object
    // header at u32::MAX must not overflow that addition (a debug panic, and
    // in release a wrapped /Size of 0).
    let pdf = b"%PDF-2.0\n4294967295 0 obj\n<< /Type /Catalog >>\nendobj\n";
    let document = Document::open(&pdf[..]).expect("repaired document opens");
    assert!(document.repaired());
    assert_eq!(
        document.trailer().get(b"Size"),
        Some(&Object::Integer(4_294_967_296)),
        "/Size covers the highest object number without wrapping"
    );
}
