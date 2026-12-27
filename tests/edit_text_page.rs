//! Appending Unicode text pages to an opened document.

#![cfg(feature = "std")]

use pdf2::{Document, Error, MutableDocument, Rect, TextLine};

const TEXT: &[u8] = include_bytes!("fixtures/text.pdf");

fn line(text: &str, y: f64, font_size: f64) -> TextLine {
    TextLine {
        text: String::from(text),
        x: 56.0,
        y,
        font_size,
    }
}

#[test]
fn opened_document_add_text_page_appends_unicode_and_preserves_pages() {
    let base = Document::open(TEXT).expect("text.pdf opens");
    let before_pages = base.page_count().expect("page count");
    let before_catalog = base.catalog().expect("catalog");
    let before_root = base.trailer().get(b"Root").cloned();
    let mut edit = MutableDocument::new(base);
    let lines = [
        line("Привет, мир!", 700.0, 18.0),
        line("你好，世界！", 660.0, 18.0),
        line("مرحبا بالعالم!", 620.0, 18.0),
        line("नमस्ते दुनिया!", 580.0, 18.0),
    ];
    let page_id = edit
        .add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), &lines)
        .expect("text page");
    assert!(page_id.number > 0, "the new page has an object number");
    assert_eq!(edit.page_count().expect("edited count"), before_pages + 1);
    assert_eq!(
        edit.base().page_count().expect("base count"),
        before_pages,
        "the base document is unchanged"
    );

    let saved = edit.save_incremental().expect("save incremental");
    assert!(
        saved.starts_with(TEXT),
        "an incremental update appends to the opened bytes"
    );
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_count().expect("reopened count"),
        before_pages + 1
    );
    assert_eq!(
        reopened.trailer().get(b"Root"),
        before_root.as_ref(),
        "the catalog reference is preserved"
    );
    assert_eq!(
        reopened.catalog().expect("reopened catalog"),
        before_catalog,
        "the catalog dictionary is preserved"
    );
    let first = reopened.page(0).expect("first page");
    assert!(
        reopened
            .extract_text(&first)
            .expect("extract first page")
            .contains("Hello, PDF 2.0"),
        "the original page still extracts"
    );
    let added = reopened.page(before_pages).expect("added page");
    assert_eq!(added.media_box, Some(Rect::new(0.0, 0.0, 612.0, 792.0)));
    let extracted = reopened.extract_text(&added).expect("extract added page");
    for line in &lines {
        assert!(
            extracted.contains(&line.text),
            "extracted {extracted:?} missing {:?}",
            line.text
        );
    }
    let content = String::from_utf8_lossy(&reopened.page_content(&added).expect("added content"))
        .into_owned();
    assert!(
        content.contains("Pdf2Uni") && content.contains("ActualText"),
        "generated Type 3 font with /ActualText expected: {content}"
    );
}

#[test]
fn opened_document_text_page_keeps_win_ansi_on_helvetica() {
    let mut edit = MutableDocument::new(Document::open(TEXT).expect("open"));
    edit.add_text_page(
        Rect::new(0.0, 0.0, 612.0, 792.0),
        &[line("Hello from an edit", 700.0, 12.0)],
    )
    .expect("text page");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let added = reopened.page(1).expect("added page");
    let content =
        String::from_utf8_lossy(&reopened.page_content(&added).expect("content")).into_owned();
    assert!(content.contains("/F1"), "{content}");
    assert!(!content.contains("Pdf2Uni"), "{content}");
    assert_eq!(
        reopened.extract_text(&added).expect("extract"),
        "Hello from an edit"
    );
}

#[test]
fn opened_document_add_text_page_refusals_leave_the_edit_unchanged() {
    let base = Document::open(TEXT).expect("open");
    let pages = base.page_count().expect("page count");
    let mut edit = MutableDocument::new(base);
    let next_before = edit.next_object();

    assert!(
        edit.add_text_page(
            Rect::new(0.0, 0.0, 0.0, 100.0),
            &[line("Привет", 10.0, 12.0)]
        )
        .is_err(),
        "a non-positive media box is refused"
    );
    assert!(
        edit.add_text_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &[TextLine {
                text: String::from("Привет"),
                x: f64::NAN,
                y: 10.0,
                font_size: 12.0,
            }],
        )
        .is_err(),
        "a non-finite coordinate is refused"
    );
    assert!(
        edit.add_text_page(Rect::new(0.0, 0.0, 100.0, 100.0), &[line("x", 10.0, 0.0)])
            .is_err(),
        "a non-positive font size is refused"
    );
    assert!(
        edit.add_text_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &[line(&"x".repeat(4097), 10.0, 12.0)],
        )
        .is_err(),
        "over-long text is refused"
    );
    let error = edit
        .add_text_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            &[line("😀\u{1F3FD}", 100.0, 20.0)],
        )
        .expect_err("an emoji modifier sequence is refused");
    assert!(matches!(error, Error::Unsupported { .. }), "{error:?}");
    assert_eq!(edit.page_count().expect("count"), pages);
    assert!(edit.changes().is_empty(), "refusals change nothing");
    assert_eq!(edit.next_object(), next_before, "no number was consumed");

    edit.base().set_page_limit(pages);
    let limit_error = edit
        .add_text_page(
            Rect::new(0.0, 0.0, 612.0, 792.0),
            &[line("Привет", 700.0, 18.0)],
        )
        .expect_err("the page ceiling is enforced");
    match limit_error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "the page tree");
            assert_eq!(limit, pages);
        }
        other => panic!("expected Error::TooMany, got {other:?}"),
    }
    assert_eq!(edit.page_count().expect("count"), pages);
    assert!(edit.changes().is_empty(), "the ceiling refusal is atomic");
    assert_eq!(edit.next_object(), next_before, "no number was consumed");
}

#[test]
fn encrypted_base_add_text_page_round_trips_through_incremental_save() {
    const ENCRYPTED: &[u8] = include_bytes!("fixtures/encrypted-r6.pdf");
    let base = Document::open_with_password(ENCRYPTED, b"user").expect("encrypted open");
    let pages = base.page_count().expect("pages");
    let first_before = base
        .extract_text(&base.page(0).expect("first page"))
        .expect("first text");
    let mut edit = MutableDocument::new(base);
    edit.add_text_page(
        Rect::new(0.0, 0.0, 612.0, 792.0),
        &[
            line("Привет, мир!", 700.0, 18.0),
            line("你好，世界！", 660.0, 18.0),
        ],
    )
    .expect("text page");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(ENCRYPTED));
    let appended = &saved[ENCRYPTED.len()..];
    assert!(
        !appended
            .windows("Привет".len())
            .any(|window| window == "Привет".as_bytes()),
        "the appended text page is encrypted on disk"
    );
    let reopened = Document::open_with_password(&saved[..], b"user").expect("reopen encrypted");
    assert_eq!(reopened.page_count().expect("count"), pages + 1);
    assert_eq!(
        reopened
            .extract_text(&reopened.page(0).expect("first page"))
            .expect("first text"),
        first_before
    );
    let added = reopened.page(pages).expect("added page");
    let text = reopened.extract_text(&added).expect("added text");
    assert!(text.contains("Привет, мир!"), "{text:?}");
    assert!(text.contains("你好，世界！"), "{text:?}");
}
