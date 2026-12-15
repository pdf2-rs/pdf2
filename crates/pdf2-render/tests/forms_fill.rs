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
fn a_text_fill_regenerates_the_appearance_and_a_button_fill_alone_does_not() {
    // The text field has /DA and /DR /Helv, so its appearance is regenerated
    // and no /NeedAppearances hand-off is needed.
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", None).expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "a regenerated appearance does not set /NeedAppearances"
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

    // The caller can demand the old hand-off explicitly.
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", Some(true))
        .expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        Some(&Object::Boolean(true)),
        "Some(true) sets the flag"
    );

    // A field with no /DA falls back to the flag.
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Bare", "x", None).expect("fill bare");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        Some(&Object::Boolean(true)),
        "an unsupported field falls back to /NeedAppearances"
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
fn the_text_fields_appearance_shows_the_new_value_after_a_fill() {
    // The fixture's /DA and /DR resolve to Helvetica; the generated Form
    // XObject is drawn on the widget rectangle, so the before page is blank
    // there and the after page has dark glyph pixels.
    let before = render_page_number(&opened(), 0, &RenderOptions::default()).expect("render");
    let dark = |rendered: &pdf2_render::RenderedPage| -> usize {
        // Widget /Rect [20 140 180 160] maps to canvas x 20..180, rows
        // 40..60 (y grows down on the raster).
        let mut count = 0;
        for y in 40..60 {
            for x in 20..180 {
                let pixel = rendered.canvas.pixel(x, y).expect("pixel");
                if pixel[0] < 128 && pixel[1] < 128 && pixel[2] < 128 {
                    count += 1;
                }
            }
        }
        count
    };
    assert_eq!(dark(&before), 0, "before the fill the text widget is blank");
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", None).expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    let after = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        dark(&after) > 0,
        "the regenerated appearance draws dark glyph pixels"
    );
    let field = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    assert!(matches!(ap.get(b"N"), Some(Object::Reference(_))));
}

#[test]
fn the_multiline_appearance_draws_its_wrapped_value() {
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Notes", "Line one\nLine two", None)
        .expect("multiline");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    let mut dark = 0;
    // Widget /Rect [20 90 180 130] maps to canvas rows 70..110.
    for y in 70..110 {
        for x in 20..180 {
            let pixel = rendered.canvas.pixel(x, y).expect("pixel");
            if pixel[0] < 128 && pixel[1] < 128 && pixel[2] < 128 {
                dark += 1;
            }
        }
    }
    assert!(dark > 0, "the multi-line appearance draws glyphs");
}

#[test]
fn the_comb_appearance_draws_its_value_in_cells() {
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Code", "AB12", None).expect("comb");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    let mut dark = 0;
    // Widget /Rect [70 55 180 80] maps to canvas rows 120..145.
    for y in 120..145 {
        for x in 70..180 {
            let pixel = rendered.canvas.pixel(x, y).expect("pixel");
            if pixel[0] < 128 && pixel[1] < 128 && pixel[2] < 128 {
                dark += 1;
            }
        }
    }
    assert!(dark > 0, "the comb appearance draws glyphs");
}

#[test]
fn the_choice_appearance_draws_the_display_string() {
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Choice", "alpha", None).expect("choice");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("opens");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    let mut dark = 0;
    // Widget /Rect [20 10 180 30] maps to canvas rows 170..190.
    for y in 170..190 {
        for x in 20..180 {
            let pixel = rendered.canvas.pixel(x, y).expect("pixel");
            if pixel[0] < 128 && pixel[1] < 128 && pixel[2] < 128 {
                dark += 1;
            }
        }
    }
    assert!(dark > 0, "the choice appearance draws glyphs");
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
