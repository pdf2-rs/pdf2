//! Filling an interactive form (12.7) and the round trip through an
//! incremental save (ADR 0006): the write side of the forms plan,
//! `docs/plans/forms.md`.
//!
//! `tests/fixtures/forms-fill.pdf` carries the three shapes the plan's
//! acceptance names: a text field at `Name.First` under a `/Kids` node (the
//! `/FT` lives on the parent, so inheritance is exercised), a checkbox
//! `Agree` whose `/AP /N` is a state dictionary (`/On` green, `/Off` grey),
//! and a signature field `Seal` that must be refused.

use std::path::{Path, PathBuf};

use pdf2::{Document, FieldValue, MutableDocument, Object};
use pdf2_render::{RenderOptions, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn opened() -> Document {
    let bytes = std::fs::read(repo("tests/fixtures/forms-fill.pdf")).expect("fixture");
    Document::open(bytes).expect("forms-fill.pdf opens")
}

fn filled() -> Vec<u8> {
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", None).expect("fill text");
    edit.set_button("Agree", "On").expect("fill button");
    edit.save_incremental().expect("save")
}

/// The `/AcroForm` dictionary of an opened document.
fn acro_form(document: &Document) -> pdf2::Dictionary {
    let catalog = document.catalog().expect("catalog");
    match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
        Some(Object::Reference(id)) => match document.get_object(*id).expect("acro") {
            Object::Dictionary(dict) => dict,
            other => panic!("/AcroForm is {other:?}"),
        },
        other => panic!("/AcroForm is {other:?}"),
    }
}

#[test]
fn a_text_fill_round_trips_through_the_incremental_save() {
    let saved = filled();
    let document = Document::open(saved).expect("the saved file opens");
    let field = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(
        field.value,
        Some(FieldValue::Text("Ada".into())),
        "/V reads back what was set"
    );
}

#[test]
fn a_button_fill_writes_v_and_as_and_reads_back() {
    let saved = filled();
    let document = Document::open(saved).expect("the saved file opens");
    let field = pdf2::field(&document, "Agree")
        .expect("lookup")
        .expect("Agree");
    assert_eq!(
        field.value,
        Some(FieldValue::Name("On".into())),
        "the field's /V is the chosen state"
    );
    let widget = &field.widgets[0];
    assert_eq!(
        widget.dict.get(b"AS").and_then(Object::as_name),
        Some(b"On".as_slice()),
        "the widget's /AS is the chosen state"
    );
}

#[test]
fn a_text_fill_sets_need_appearances_and_a_button_fill_alone_does_not() {
    // Text only: the flag is set, because the appearance is not regenerated.
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", None).expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        Some(&Object::Boolean(true)),
        "a text write sets /NeedAppearances true"
    );

    // Button only: the flag is left alone, because the appearances are
    // already correct.
    let mut edit = MutableDocument::new(opened());
    edit.set_button("Agree", "On").expect("fill button");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "a button-only fill leaves /NeedAppearances alone"
    );

    // The caller can say otherwise.
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", Some(false))
        .expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "the caller declined the flag"
    );
}

#[test]
fn the_checkbox_pixel_changes_when_the_state_is_chosen() {
    // Before: /V /Off and no /AS — the first state in the dictionary is the
    // grey /Off.
    let before = render_page_number(&opened(), 0, &RenderOptions::default()).expect("render");
    // The checkbox is at /Rect [20 40 60 80] in user space, which is rows
    // 120–160 of the 200-pixel canvas (y grows downwards on the raster).
    let before_pixel = before.canvas.pixel(40, 140).expect("pixel");

    // After: /AS /On selects the green appearance.
    let saved = filled();
    let document = Document::open(saved).expect("opens");
    let after = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    let after_pixel = after.canvas.pixel(40, 140).expect("pixel");

    assert_ne!(
        before_pixel, after_pixel,
        "the checkbox pixel changes from /Off to /On: the /AS mechanism"
    );
    // Green is the /On appearance (0 1 0 rg).
    assert_eq!(after_pixel, [0, 255, 0, 255], "the /On state is green");
}

#[test]
fn the_text_fields_appearance_is_unchanged_by_a_fill() {
    // The decision of the plan: values now, appearances when the
    // standard-14 plan lands. A text fill does not regenerate the
    // appearance, so the page is pixel-identical before and after — the
    // text widget carries no /AP, so there is nothing to draw for it
    // either way. (The checkbox is a separate test: its pixel *does*
    // change, because /AS is the mechanism there.)
    let before = render_page_number(&opened(), 0, &RenderOptions::default()).expect("render");
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", None).expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    let after = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(
        before.canvas.pixels(),
        after.canvas.pixels(),
        "the text field's appearance is untouched"
    );
}

#[test]
fn the_four_refusals_each_name_the_field() {
    let mut edit = MutableDocument::new(opened());

    let unknown = edit
        .set_text("NoSuchField", "x", None)
        .expect_err("unknown name");
    assert!(
        unknown.to_string().contains("NoSuchField"),
        "{unknown} names the field"
    );

    let button = edit
        .set_text("Agree", "x", None)
        .expect_err("set_text on a button");
    assert!(
        button.to_string().contains("Agree"),
        "{button} names the field"
    );

    let state = edit
        .set_button("Agree", "Nope")
        .expect_err("a state the /AP does not carry");
    assert!(
        state.to_string().contains("Agree"),
        "{state} names the field"
    );

    let signature = edit
        .set_text("Seal", "x", None)
        .expect_err("a signature field");
    assert!(
        signature.to_string().contains("Seal"),
        "{signature} names the field"
    );
    let signature = edit
        .set_button("Seal", "On")
        .expect_err("set_button on a signature");
    assert!(
        signature.to_string().contains("Seal"),
        "{signature} names the field"
    );
}

#[test]
fn a_text_value_outside_pdfdocencoding_is_written_utf16_with_a_bom() {
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "日本語", None)
        .expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    let field = pdf2::field(&document, "Name.First")
        .expect("field")
        .expect("found");
    // Read the raw /V back to prove the encoding rule, not just the round trip.
    let dict = field.dict(&document).expect("dict");
    let string = dict
        .get(b"V")
        .and_then(Object::as_string)
        .expect("/V string");
    assert_eq!(
        &string.as_bytes()[..2],
        &[0xFE, 0xFF],
        "a value with no PDFDocEncoding form is UTF-16BE behind a BOM"
    );
    assert_eq!(string.text_value(), "日本語", "and reads back");
}
