#[test]
fn annotation_ids_match_annotation_flags() {
    let document = pdf2::Document::open(include_bytes!("fixtures/annotations.pdf")).expect("opens");
    let ids = document.page_annotation_ids(0).expect("ids");
    let flags = document.page_annotation_flags(0).expect("flags");
    assert_eq!(ids.len(), flags.len());
    assert!(ids.iter().any(Option::is_some));
}
