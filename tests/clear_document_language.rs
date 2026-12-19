#[test]
fn clear_document_language_removes_catalog_lang() {
    let base = pdf2::Document::open(include_bytes!("fixtures/text.pdf")).expect("opens");
    let mut edit = pdf2::MutableDocument::new(base);
    edit.set_document_language("en-GB").expect("set");
    let saved = edit.save_incremental().expect("save");
    let document = pdf2::Document::open(saved).expect("reopens");
    assert_eq!(
        document.document_language().expect("lang").as_deref(),
        Some("en-GB")
    );
    let mut clear = pdf2::MutableDocument::new(document);
    clear.clear_document_language().expect("clear");
    let cleared = pdf2::Document::open(clear.save_incremental().expect("save")).expect("reopens");
    assert_eq!(cleared.document_language().expect("lang"), None);
}
