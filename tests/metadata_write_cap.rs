use pdf2::{Document, Error, MutableDocument};

#[test]
fn metadata_writes_are_capped_at_the_reader_limit() {
    let base = Document::open(include_bytes!("fixtures/text.pdf")).expect("open");
    let mut edit = MutableDocument::new(base);
    let limit = 1 << 20;
    let packet = vec![b' '; limit + 1];
    assert!(matches!(
        edit.set_metadata(&packet),
        Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: got
        }) if got == limit
    ));
}
