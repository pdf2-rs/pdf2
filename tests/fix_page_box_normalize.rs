use pdf2::{Document, MutableDocument, Rect};

const TEXT: &[u8] = include_bytes!("fixtures/text.pdf");

#[test]
fn page_box_setters_normalize_inverted_rects() {
    let document = Document::open(TEXT).expect("opens");
    let mut edit = MutableDocument::new(document);
    let inverted = Rect {
        x0: 200.0,
        y0: 300.0,
        x1: 0.0,
        y1: 0.0,
    };
    edit.set_page_media_box(0, inverted).expect("media box");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let page = reopened.page(0).expect("page");
    assert_eq!(page.media_box, Some(Rect::new(0.0, 0.0, 200.0, 300.0)));
}
