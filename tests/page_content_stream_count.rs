#[test]
fn page_content_stream_count_sees_content_streams() {
    let document = pdf2::Document::open(include_bytes!("fixtures/text.pdf")).expect("opens");
    assert_eq!(document.page_content_stream_count(0).expect("count"), 1);
    let blank = pdf2::Document::open(include_bytes!("fixtures/blank-page.pdf")).expect("opens");
    assert_eq!(blank.page_content_stream_count(0).expect("count"), 1);
}
