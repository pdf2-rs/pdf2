//! Form value authoring is held to the reader's 4096-byte text cap.

use pdf2::{Document, Error, MutableDocument};

fn opened_form() -> Document {
    Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("open form")
}

fn over_long() -> String {
    "x".repeat(4097)
}

#[test]
fn set_text_refuses_a_value_past_the_text_cap() {
    let mut edit = MutableDocument::new(opened_form());
    assert!(matches!(
        edit.set_text("Name.First", &over_long(), None),
        Err(Error::TooMany {
            what: "a text string",
            limit: 4096
        })
    ));
    assert!(edit.changes().is_empty(), "refusal wrote no object");
}

#[test]
fn set_default_refuses_a_value_past_the_text_cap() {
    let mut edit = MutableDocument::new(opened_form());
    assert!(matches!(
        edit.set_default("Name.First", &over_long()),
        Err(Error::TooMany {
            what: "a text string",
            limit: 4096
        })
    ));
    assert!(edit.changes().is_empty(), "refusal wrote no object");
}

#[test]
fn set_choice_refuses_a_selection_past_the_text_cap() {
    let mut edit = MutableDocument::new(opened_form());
    assert!(matches!(
        edit.set_choice("Choice", &[&over_long()]),
        Err(Error::TooMany {
            what: "a text string",
            limit: 4096
        })
    ));
    assert!(edit.changes().is_empty(), "refusal wrote no object");
}

#[test]
fn set_text_accepts_the_cap_boundary_and_round_trips() {
    let mut edit = MutableDocument::new(opened_form());
    let value = "x".repeat(4096);
    edit.set_text("Name.First", &value, Some(true))
        .expect("cap boundary accepted");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(
        field.value,
        Some(pdf2::FieldValue::Text(value)),
        "boundary value reads back"
    );
}
