//! Text and metadata authoring is held to the same caps as the readers.

use pdf2::{Document, DocumentBuilder, DocumentInfo, Error, MutableDocument};

const TEXT_LIMIT: usize = 4096;
const XMP_LIMIT: usize = 1 << 20;

fn opened() -> Document {
    Document::open(include_bytes!("fixtures/text.pdf")).expect("open")
}

fn opened_form() -> Document {
    Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("open form")
}

fn over_long() -> String {
    "x".repeat(TEXT_LIMIT + 1)
}

#[test]
fn builder_info_text_fields_are_capped() {
    let mut builder = DocumentBuilder::new();
    let accepted = DocumentInfo {
        title: Some("x".repeat(TEXT_LIMIT)),
        ..DocumentInfo::default()
    };
    builder
        .set_info_fields(&accepted)
        .expect("cap boundary accepted");
    let refused = DocumentInfo {
        title: Some(over_long()),
        ..DocumentInfo::default()
    };
    assert!(matches!(
        builder.set_info_fields(&refused),
        Err(Error::TooMany {
            what: "a text string",
            limit: TEXT_LIMIT
        })
    ));
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(reopened.info_fields().expect("info"), Some(accepted));
}

#[test]
fn mutable_info_text_fields_are_capped() {
    let mut edit = MutableDocument::new(opened());
    let refused = DocumentInfo {
        author: Some(over_long()),
        ..DocumentInfo::default()
    };
    assert!(matches!(
        edit.set_info_fields(&refused),
        Err(Error::TooMany {
            what: "a text string",
            limit: TEXT_LIMIT
        })
    ));
    assert!(edit.changes().is_empty(), "refusal wrote no object");
}

#[test]
fn document_language_is_capped() {
    let mut edit = MutableDocument::new(opened());
    assert!(matches!(
        edit.set_document_language(&over_long()),
        Err(Error::TooMany {
            what: "a text string",
            limit: TEXT_LIMIT
        })
    ));
    assert!(edit.changes().is_empty(), "refusal wrote no object");
}

#[test]
fn field_default_appearance_is_capped() {
    let mut edit = MutableDocument::new(opened_form());
    assert!(matches!(
        edit.set_field_default_appearance("Name.First", Some(&over_long())),
        Err(Error::TooMany {
            what: "a text string",
            limit: TEXT_LIMIT
        })
    ));
    assert!(edit.changes().is_empty(), "refusal wrote no object");
}

#[test]
fn builder_metadata_over_xmp_limit_is_refused_on_save() {
    let mut builder = DocumentBuilder::new();
    builder.set_metadata(vec![b' '; XMP_LIMIT + 1]);
    assert!(matches!(
        builder.save(),
        Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: XMP_LIMIT
        })
    ));
    let mut boundary = DocumentBuilder::new();
    boundary.set_metadata(vec![b' '; XMP_LIMIT]);
    assert!(Document::open(boundary.save().expect("boundary saves")).is_ok());
}
