use pdf2::{Document, MutableDocument, field};

#[test]
fn a_rejected_button_state_leaves_the_field_unchanged() {
    let bytes = std::fs::read("tests/fixtures/forms-fill.pdf").expect("fixture");
    let before = Document::open(&bytes[..]).expect("opens");
    let original = field(&before, "Agree")
        .expect("lookup")
        .expect("Agree")
        .value
        .clone();
    let mut edit = MutableDocument::new(before);
    assert!(edit.set_button("Agree", "NotAState").is_err());
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let value = field(&reopened, "Agree")
        .expect("lookup")
        .expect("Agree")
        .value
        .clone();
    assert_eq!(value, original, "the rejected fill must not write /V");
}
