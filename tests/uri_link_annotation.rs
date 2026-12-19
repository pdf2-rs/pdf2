#[test]
fn uri_link_annotation_round_trips() {
    let base = pdf2::Document::open(include_bytes!("fixtures/text.pdf")).expect("opens");
    let mut edit = pdf2::MutableDocument::new(base);
    let id = edit
        .add_uri_link_annotation(
            0,
            pdf2::Rect::new(20.0, 30.0, 10.0, 5.0),
            "https://example.test/",
        )
        .expect("add");
    assert!(id.number > 0);
    let saved = edit.save_incremental().expect("save");
    let document = pdf2::Document::open(saved).expect("reopens");
    let page = document.page(0).expect("page");
    let links = document.links_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].rect, pdf2::Rect::new(10.0, 5.0, 20.0, 30.0));
    assert!(
        matches!(&links[0].action, pdf2::LinkAction::Uri(uri) if uri == "https://example.test/")
    );
}
