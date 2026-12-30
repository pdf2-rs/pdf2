use super::MutableDocument;
use crate::Object;
use crate::document::Document;

fn opened() -> Document {
    Document::open(include_bytes!("../../tests/fixtures/text.pdf")).expect("open")
}

fn opened_form() -> Document {
    Document::open(include_bytes!("../../tests/fixtures/forms-fill.pdf")).expect("open")
}

#[test]
fn insert_page_places_content_at_the_requested_index() {
    let mut edit = MutableDocument::new(opened());
    edit.insert_page(0, b"0 0 1 rg 10 10 50 50 re f")
        .expect("insert");
    assert_eq!(edit.page_count().expect("count"), 2);
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.page_count().expect("count"), 2);
    assert!(
        !reopened
            .extract_text(&reopened.page(0).expect("page"))
            .expect("text")
            .contains("Hello, PDF 2.0")
    );
    assert!(
        reopened
            .extract_text(&reopened.page(1).expect("page"))
            .expect("text")
            .contains("Hello, PDF 2.0")
    );
    assert!(edit.insert_page(9, b"").is_err());
}

#[test]
fn form_need_appearances_round_trips() {
    let mut edit = MutableDocument::new(opened_form());
    edit.set_form_need_appearances(true).expect("set flag");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let catalog = reopened.catalog().expect("catalog");
    let acro_id = catalog
        .as_dict()
        .and_then(|dict| dict.get(b"AcroForm"))
        .and_then(Object::as_reference)
        .expect("/AcroForm");
    let acro = reopened.get_object(acro_id).expect("acroform");
    assert_eq!(
        acro.as_dict().and_then(|dict| dict.get(b"NeedAppearances")),
        Some(&Object::Boolean(true))
    );
    assert!(
        MutableDocument::new(opened())
            .set_form_need_appearances(true)
            .is_err()
    );
}

#[test]
fn document_language_round_trips() {
    let mut edit = MutableDocument::new(opened());
    edit.set_document_language("de-DE").expect("set language");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let catalog = reopened.catalog().expect("catalog");
    let Some(Object::String(text)) = catalog.as_dict().and_then(|dict| dict.get(b"Lang")) else {
        panic!("catalog /Lang missing");
    };
    assert_eq!(text.text_value(), "de-DE");
}

#[test]
fn page_user_unit_round_trips_and_refuses_non_positive_values() {
    let mut edit = MutableDocument::new(opened());
    assert!(edit.set_page_user_unit(0, 0.0).is_err());
    assert!(edit.set_page_user_unit(0, f64::NAN).is_err());
    edit.set_page_user_unit(0, 2.5).expect("set user unit");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    assert_eq!(reopened.page_user_unit(&page).expect("unit"), 2.5);
}
