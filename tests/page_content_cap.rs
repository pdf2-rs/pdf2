//! Authored page content streams are held to the reader's 4096-stream cap.

use pdf2::{Document, Error, MutableDocument};

fn opened() -> Document {
    Document::open(include_bytes!("fixtures/text.pdf")).expect("open")
}

#[test]
fn append_and_prepend_refuse_past_the_content_stream_cap() {
    let mut edit = MutableDocument::new(opened());
    edit.replace_page_content(0, b"q Q").expect("replace");
    for _ in 0..4095 {
        edit.append_page_content(0, b"q Q").expect("below the cap");
    }
    assert!(matches!(
        edit.prepend_page_content(0, b"q Q"),
        Err(Error::TooMany {
            what: "page content streams",
            limit: 4096
        })
    ));
    assert!(matches!(
        edit.append_page_content(0, b"q Q"),
        Err(Error::TooMany {
            what: "page content streams",
            limit: 4096
        })
    ));
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page(0).expect("page").contents.len(),
        4096,
        "the cap boundary still reads back"
    );
}
