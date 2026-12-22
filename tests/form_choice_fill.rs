//! Choice fields (12.7.4.4) and generated form appearances.

use pdf2::{Document, FieldKind, FieldValue, MutableDocument, Object};

const FIXTURE: &[u8] = include_bytes!("fixtures/forms-fill.pdf");

fn opened() -> Document {
    Document::open(FIXTURE).expect("forms-fill.pdf opens")
}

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

fn field_pdf(field: &str, acroform: &str) -> Vec<u8> {
    let objects = [
        String::from("<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Annots [5 0 R] >>",
        ),
        String::from("<< /Length 0 >>\nstream\n\nendstream"),
        String::from(field),
        String::from("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
        String::from(acroform),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn multi_choice_pdf() -> Vec<u8> {
    field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Pick) /FT /Ch /Ff 2097152 \
         /Opt [(one) [(two) (Second)] (three)] /V () /Rect [20 100 180 180] \
         /DA (/Helv 12 Tf 0 g) /MK << /BG [0.9 0.95 1] /BC [0 0 0] >> \
         /BS << /W 2 >> >>",
        "<< /Fields [5 0 R] /DR << /Font << /Helv 6 0 R >> >> >>",
    )
}

fn appearance_stream(document: &Document, field: &pdf2::Field) -> pdf2::Stream {
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    let Some(Object::Reference(id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let Object::Stream(stream) = document.get_object(*id).expect("stream") else {
        panic!("expected appearance stream");
    };
    stream
}

fn appearance_content(document: &Document, field: &pdf2::Field) -> String {
    String::from_utf8_lossy(appearance_stream(document, field).data()).into_owned()
}

#[test]
fn set_choice_single_select_writes_v_i_and_the_display_appearance() {
    let document = opened();
    let choice = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(choice.kind, FieldKind::Choice);
    assert!(choice.is_combo(), "the fixture is a combo box");
    assert!(!choice.is_multi_select());
    assert!(!choice.is_editable());
    assert!(
        choice
            .selected_indices(&document)
            .expect("indices")
            .is_empty()
    );

    let mut edit = MutableDocument::new(opened());
    edit.set_choice("Choice", &["alpha"]).expect("select alpha");
    let saved_bytes = edit.save_incremental().expect("save");
    assert_eq!(
        acro_form(&Document::open(&saved_bytes[..]).expect("opens")).get(b"NeedAppearances"),
        None,
        "a regenerated choice appearance clears the hand-off"
    );
    let document = Document::open(saved_bytes).expect("reopen");
    let field = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(field.value, Some(FieldValue::Text("alpha".into())));
    assert_eq!(field.selected_indices(&document).expect("indices"), [0]);
    let content = appearance_content(&document, &field);
    assert!(content.contains("(Alpha display) Tj"), "{content}");

    // A display string resolves to its export value in /V and /I.
    let mut edit = MutableDocument::new(opened());
    edit.set_choice("Choice", &["Alpha display"])
        .expect("select by display");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    let field = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(field.value, Some(FieldValue::Text("alpha".into())));
    assert_eq!(field.selected_indices(&document).expect("indices"), [0]);
}

#[test]
fn set_choice_multi_select_writes_array_v_sorted_i_and_lines() {
    let mut edit = MutableDocument::new(Document::open(multi_choice_pdf()).expect("opens"));
    let before = pdf2::field(edit.base(), "Pick")
        .expect("lookup")
        .expect("Pick");
    assert!(before.is_multi_select());
    assert!(!before.is_combo());
    assert_eq!(
        before.choices(edit.base()).expect("choices"),
        [
            pdf2::ChoiceOption {
                export: "one".into(),
                display: "one".into()
            },
            pdf2::ChoiceOption {
                export: "two".into(),
                display: "Second".into()
            },
            pdf2::ChoiceOption {
                export: "three".into(),
                display: "three".into()
            },
        ]
    );

    edit.set_choice("Pick", &["three", "one"]).expect("multi");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    assert_eq!(acro_form(&document).get(b"NeedAppearances"), None);
    let field = pdf2::field(&document, "Pick")
        .expect("lookup")
        .expect("Pick");
    assert_eq!(
        field.choice_values(&document).expect("values"),
        ["one", "three"],
        "multi-select /V is an array in /Opt order"
    );
    assert_eq!(field.selected_indices(&document).expect("indices"), [0, 2]);
    let dict = field.dict(&document).expect("dict");
    assert!(matches!(dict.get(b"V"), Some(Object::Array(items)) if items.len() == 2));
    assert!(matches!(dict.get(b"I"), Some(Object::Array(items)) if items.len() == 2));
    let stream = appearance_stream(&document, &field);
    let content = String::from_utf8_lossy(stream.data());
    assert!(content.contains("(one) Tj"), "{content}");
    assert!(content.contains("(three) Tj"), "{content}");
    assert!(content.contains(" rg\n"), "MK /BG background: {content}");
    assert!(content.contains(" RG\n"), "MK /BC border: {content}");
    let resources = stream.dict().get(b"Resources").and_then(Object::as_dict);
    assert!(
        resources
            .and_then(|dict| dict.get(b"Font"))
            .and_then(Object::as_dict)
            .is_some_and(|fonts| fonts.get(b"Helv").is_some()),
        "the form resources carry /Helv"
    );

    // A single selection on a multi-select field is still an array, and a
    // display string resolves to its export value.
    let mut edit = MutableDocument::new(Document::open(multi_choice_pdf()).expect("opens"));
    edit.set_choice("Pick", &["Second"]).expect("display");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Pick")
        .expect("lookup")
        .expect("Pick");
    assert_eq!(field.value, Some(FieldValue::Text("two".into())));
    assert_eq!(field.choice_values(&document).expect("values"), ["two"]);
    assert_eq!(field.selected_indices(&document).expect("indices"), [1]);

    // An empty selection clears the value and the appearance text.
    let mut edit = MutableDocument::new(Document::open(multi_choice_pdf()).expect("opens"));
    edit.set_choice("Pick", &[]).expect("clear");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Pick")
        .expect("lookup")
        .expect("Pick");
    assert_eq!(field.value, Some(FieldValue::Text(String::new())));
    assert!(field.choice_values(&document).expect("values").is_empty());
    assert!(
        field
            .selected_indices(&document)
            .expect("indices")
            .is_empty()
    );
    let content = appearance_content(&document, &field);
    assert!(!content.contains(" Tj"), "{content}");
}

#[test]
fn set_choice_refusals_name_or_refuse_the_field() {
    let mut edit = MutableDocument::new(opened());
    let unknown = edit
        .set_choice("NoSuchField", &["x"])
        .expect_err("unknown field");
    assert!(unknown.to_string().contains("NoSuchField"), "{unknown}");
    let text = edit
        .set_choice("Name.First", &["x"])
        .expect_err("text field");
    assert!(text.to_string().contains("Name.First"), "{text}");
    let button = edit.set_choice("Agree", &["On"]).expect_err("button field");
    assert!(button.to_string().contains("Agree"), "{button}");
    let signature = edit.set_choice("Seal", &["x"]).expect_err("signature");
    assert!(signature.to_string().contains("Seal"), "{signature}");
    let multi = edit
        .set_choice("Choice", &["alpha", "Beta"])
        .expect_err("single-select field");
    assert!(multi.to_string().contains("Choice"), "{multi}");
    let unknown_value = edit
        .set_choice("Choice", &["nope"])
        .expect_err("not an option");
    assert!(
        unknown_value.to_string().contains("Choice"),
        "{unknown_value}"
    );
    edit.set_field_read_only("Choice", true).expect("read-only");
    let read_only = edit
        .set_choice("Choice", &["alpha"])
        .expect_err("read-only field");
    assert!(read_only.to_string().contains("Choice"), "{read_only}");

    let no_opt = field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (NoOpt) /FT /Ch \
         /Rect [20 20 180 50] >>",
        "<< /Fields [5 0 R] >>",
    );
    let error = MutableDocument::new(Document::open(no_opt).expect("opens"))
        .set_choice("NoOpt", &["x"])
        .expect_err("no /Opt");
    assert!(error.to_string().contains("NoOpt"), "{error}");

    let malformed = field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (BadOpt) /FT /Ch /Opt 42 \
         /Rect [20 20 180 50] >>",
        "<< /Fields [5 0 R] >>",
    );
    let error = MutableDocument::new(Document::open(malformed).expect("opens"))
        .set_choice("BadOpt", &["x"])
        .expect_err("malformed /Opt");
    assert!(error.to_string().contains("/Opt"), "{error}");
}

#[test]
fn an_editable_combo_accepts_a_value_outside_its_options() {
    let mut edit = MutableDocument::new(opened());
    edit.set_field_editable("Choice", true)
        .expect("editable combo");
    edit.set_choice("Choice", &["custom"])
        .expect("custom value");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    assert_eq!(acro_form(&document).get(b"NeedAppearances"), None);
    let field = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(field.value, Some(FieldValue::Text("custom".into())));
    assert!(
        field
            .selected_indices(&document)
            .expect("indices")
            .is_empty()
    );
    let content = appearance_content(&document, &field);
    assert!(content.contains("(custom) Tj"), "{content}");
}

#[test]
fn regenerate_form_appearances_rebuilds_text_and_choice_from_their_values() {
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Name.First", "Ada", Some(true))
        .expect("text hand-off");
    edit.set_text("Choice", "alpha", Some(true))
        .expect("choice hand-off");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        Some(&Object::Boolean(true)),
        "the hand-off was requested"
    );

    let mut edit = MutableDocument::new(document);
    edit.regenerate_form_appearances().expect("regenerate");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "all widget-bearing text/choice fields regenerated"
    );
    let name = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    let content = appearance_content(&document, &name);
    assert!(content.contains("(Ada) Tj"), "{content}");
    let choice = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    let content = appearance_content(&document, &choice);
    assert!(content.contains("(Alpha display) Tj"), "{content}");
}

#[test]
fn a_text_field_without_da_or_dr_falls_back_to_helvetica_and_escapes() {
    let bytes = field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Name) /FT /Tx \
         /Rect [20 100 180 140] /MK << /BG [0.9 0.9 0.9] /BC [0 0 0] >> >>",
        "<< /Fields [5 0 R] >>",
    );
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_text("Name", "A (test)\\path", None)
        .expect("fill fallback");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "the fallback draws an appearance"
    );
    let field = pdf2::field(&document, "Name")
        .expect("lookup")
        .expect("Name");
    let stream = appearance_stream(&document, &field);
    let content = String::from_utf8_lossy(stream.data());
    assert!(content.contains("/Helv 12 Tf 0 g"), "{content}");
    assert!(content.contains("(A \\(test\\)\\\\path) Tj"), "{content}");
    assert!(content.contains(" rg\n"), "{content}");
    assert!(content.contains(" RG\n"), "{content}");
    let fonts = stream
        .dict()
        .get(b"Resources")
        .and_then(Object::as_dict)
        .and_then(|dict| dict.get(b"Font"))
        .and_then(Object::as_dict)
        .expect("form fonts");
    assert!(fonts.get(b"Helv").is_some(), "Helvetica resource embedded");
}

#[test]
fn a_zero_border_width_does_not_paint_the_mk_border() {
    let bytes = field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Name) /FT /Tx \
         /Rect [20 100 180 140] /DA (/Helv 12 Tf 0 g) \
         /MK << /BG [0.9 0.9 0.9] /BC [0 0 0] >> /BS << /W 0 >> >>",
        "<< /Fields [5 0 R] /DR << /Font << /Helv 6 0 R >> >> >>",
    );
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_text("Name", "Ada", None).expect("fill text");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Name")
        .expect("lookup")
        .expect("Name");
    let content = appearance_content(&document, &field);
    assert!(
        content.contains(" rg\n"),
        "the background still paints: {content}"
    );
    assert!(
        !content.contains(" RG\n"),
        "an explicit zero border width draws no border: {content}"
    );
}

#[test]
fn set_text_on_a_choice_stores_the_export_value_for_a_display_string() {
    // `/Opt` is `[(alpha) (Alpha display) (Beta) (Beta display)]`; /V must
    // hold the option's export value, not the label set_text was given.
    let mut edit = MutableDocument::new(opened());
    edit.set_text("Choice", "Alpha display", None)
        .expect("fill choice by display");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(field.value, Some(FieldValue::Text("alpha".into())));
    assert_eq!(field.selected_indices(&document).expect("indices"), [0]);
}

#[test]
fn set_default_on_a_choice_stores_the_export_value_for_a_display_string() {
    let mut edit = MutableDocument::new(opened());
    edit.set_default("Choice", "Alpha display")
        .expect("choice default by display");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(field.default, Some(FieldValue::Text("alpha".into())));
}
