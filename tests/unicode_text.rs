//! Unicode authoring: generated Type 3 text pages extract back as the text
//! they were created from, including non-Latin scripts.

use pdf2::{DocumentBuilder, Rect, TextLine};

#[cfg(feature = "std")]
use pdf2::{Document, Error};

#[cfg(feature = "std")]
fn line(text: &str, y: f64, font_size: f64) -> TextLine {
    TextLine {
        text: String::from(text),
        x: 56.0,
        y,
        font_size,
    }
}

#[cfg(feature = "std")]
#[test]
fn multilingual_text_page_extracts_every_script() {
    let lines = [
        line("Привет, мир!", 700.0, 18.0),
        line("你好，世界！", 660.0, 18.0),
        line("こんにちは世界！", 620.0, 18.0),
        line("مرحبا", 580.0, 18.0),
        line("नमस्ते दुनिया!", 540.0, 18.0),
    ];
    let mut builder = DocumentBuilder::new();
    builder
        .add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), &lines)
        .expect("text page");
    let bytes = builder.save().expect("save");
    let document = Document::open(&bytes[..]).expect("open");
    let page = document.page(0).expect("page");
    let text = document.extract_text(&page).expect("extract");
    for expected in [
        "Привет, мир!",
        "你好，世界！",
        "こんにちは世界！",
        "مرحبا",
        "नमस्ते दुनिया!",
    ] {
        assert!(
            text.contains(expected),
            "extracted {text:?} missing {expected:?}"
        );
    }
}

#[cfg(feature = "std")]
#[test]
fn supplementary_plane_text_page_extracts_exact_text() {
    let text = "😀 𠀀 𐐀 😀\u{E0100}";
    let lines = [line(text, 700.0, 24.0)];
    let mut builder = DocumentBuilder::new();
    builder
        .add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), &lines)
        .expect("text page");
    let bytes = builder.save().expect("save");
    let document = Document::open(&bytes[..]).expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("extract"), text);
}

#[cfg(feature = "std")]
#[test]
fn emoji_modifier_sequence_is_refused_before_mutation() {
    let mut builder = DocumentBuilder::new();
    let error = builder
        .add_text_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            &[line("😀\u{1F3FD}", 100.0, 20.0)],
        )
        .expect_err("unsupported emoji appearance must not be silently dropped");
    assert!(matches!(
        error,
        Error::Unsupported {
            what: "emoji modifier sequences without a shaped emoji font"
        }
    ));
    assert_eq!(builder.page_count(), 0);
}

#[test]
fn unicode_text_page_rejects_invalid_line_geometry() {
    let mut builder = DocumentBuilder::new();
    let bad = TextLine {
        text: String::from("Привет"),
        x: f64::NAN,
        y: 10.0,
        font_size: 12.0,
    };
    assert!(
        builder
            .add_text_page(Rect::new(0.0, 0.0, 100.0, 100.0), &[bad])
            .is_err()
    );
    assert_eq!(builder.page_count(), 0);
}

#[cfg(feature = "std")]
#[test]
fn cyrillic_form_value_gets_a_unicode_appearance_not_mojibake() {
    let fixture = include_bytes!("fixtures/forms-fill.pdf");
    let mut edit = pdf2::MutableDocument::new(Document::open(&fixture[..]).expect("open"));
    edit.set_text("Name.First", "ййй", None).expect("set text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    let field = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(
        field.value,
        Some(pdf2::FieldValue::Text(String::from("ййй")))
    );
    let bytes = String::from_utf8_lossy(&saved);
    assert!(bytes.contains("Pdf2Uni"), "generated Type3 font missing");
    assert!(
        !bytes.contains("þÿ"),
        "UTF-16 bytes leaked into WinAnsi text"
    );
}

#[cfg(feature = "std")]
#[test]
fn unicode_text_pages_split_into_multiple_type3_fonts() {
    let text: String = (0_u32..300)
        .filter_map(|offset| char::from_u32(0x4E00 + offset))
        .collect();
    let lines = [line(&text, 600.0, 12.0)];
    let mut builder = DocumentBuilder::new();
    builder
        .add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), &lines)
        .expect("text page");
    let bytes = builder.save().expect("save");
    let document = Document::open(&bytes[..]).expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("extract"), text);
    assert!(String::from_utf8_lossy(&bytes).contains("Pdf2Uni1"));
}

#[cfg(feature = "std")]
#[test]
fn ascii_and_mixed_text_pages_pick_helvetica_or_type3_per_line() {
    let ascii = [line("Hello from Helvetica", 700.0, 12.0)];
    let mut builder = DocumentBuilder::new();
    builder
        .add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), &ascii)
        .expect("ascii page");
    let ascii_bytes = builder.save().expect("save");
    let ascii_doc = Document::open(&ascii_bytes[..]).expect("open");
    let ascii_page = ascii_doc.page(0).expect("page");
    let ascii_content =
        String::from_utf8_lossy(&ascii_doc.page_content(&ascii_page).expect("content"))
            .into_owned();
    assert!(ascii_content.contains("/F1"), "{ascii_content}");
    assert!(!ascii_content.contains("Pdf2Uni"), "{ascii_content}");
    assert_eq!(
        ascii_doc.extract_text(&ascii_page).expect("extract"),
        "Hello from Helvetica"
    );

    let mixed = [
        line("English line", 700.0, 12.0),
        line("Привет, мир!", 680.0, 12.0),
    ];
    let mut builder = DocumentBuilder::new();
    builder
        .add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), &mixed)
        .expect("mixed page");
    let mixed_bytes = builder.save().expect("save");
    let mixed_doc = Document::open(&mixed_bytes[..]).expect("open");
    let mixed_page = mixed_doc.page(0).expect("page");
    let mixed_content =
        String::from_utf8_lossy(&mixed_doc.page_content(&mixed_page).expect("content"))
            .into_owned();
    assert!(mixed_content.contains("/F1"), "{mixed_content}");
    assert!(mixed_content.contains("Pdf2Uni"), "{mixed_content}");
    let extracted = mixed_doc.extract_text(&mixed_page).expect("extract");
    assert!(extracted.contains("English line"));
    assert!(extracted.contains("Привет, мир!"), "{extracted}");
}

#[cfg(feature = "std")]
#[test]
fn unicode_free_text_and_form_values_survive_other_scripts() {
    let fixture = include_bytes!("fixtures/forms-fill.pdf");
    let mut edit = pdf2::MutableDocument::new(Document::open(&fixture[..]).expect("open"));
    edit.set_text("Name.First", "您好 مرحبا नमस्ते", None)
        .expect("form text");
    edit.add_free_text_annotation(
        0,
        Rect::new(10.0, 10.0, 220.0, 45.0),
        "Привет, мир! 你好",
        12.0,
        [0.0, 0.0, 0.0],
    )
    .expect("free text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    let field = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(
        field.value,
        Some(pdf2::FieldValue::Text(String::from("您好 مرحبا नमस्ते")))
    );
    let bytes = String::from_utf8_lossy(&saved);
    assert!(bytes.contains("Pdf2Uni"), "Unicode appearance font missing");
    assert!(!bytes.contains("þÿ"), "UTF-16 bytes leaked into WinAnsi");
}

#[cfg(feature = "std")]
#[test]
fn multiword_arabic_is_refused_before_builder_mutation() {
    for text in ["مرحبا بالعالم", "مرحبا بالعالم!", "ب ت"] {
        let mut builder = DocumentBuilder::new();
        let error = builder
            .add_text_page(
                Rect::new(0.0, 0.0, 612.0, 792.0),
                &[line(text, 700.0, 18.0)],
            )
            .expect_err("multiword RTL must be refused");
        assert!(error.to_string().contains("multiword Arabic"), "{error}");
        assert_eq!(builder.page_count(), 0, "refusal changed the builder");
    }
}

#[cfg(feature = "std")]
#[test]
fn multiword_arabic_form_edit_is_atomic() {
    let fixture = include_bytes!("fixtures/forms-fill.pdf");
    let mut edit = pdf2::MutableDocument::new(Document::open(&fixture[..]).expect("open"));
    let before_bytes = edit.save_incremental().expect("before");
    let before_document = Document::open(&before_bytes[..]).expect("before document");
    let before = pdf2::field(&before_document, "Name.First")
        .expect("before lookup")
        .expect("before field")
        .value;

    let error = edit
        .set_text("Name.First", "مرحبا بالعالم", None)
        .expect_err("multiword appearance must be refused");
    assert!(error.to_string().contains("multiword Arabic"), "{error}");

    let after_bytes = edit.save_incremental().expect("after");
    let after_document = Document::open(&after_bytes[..]).expect("after document");
    let after = pdf2::field(&after_document, "Name.First")
        .expect("after lookup")
        .expect("after field")
        .value;
    assert_eq!(after, before, "failed appearance changed the field");
}

#[cfg(not(feature = "std"))]
#[test]
fn open_type_scripts_are_available_in_the_alloc_build() {
    let mut builder = DocumentBuilder::new();
    let lines = [
        TextLine {
            text: String::from("مرحبا"),
            x: 10.0,
            y: 40.0,
            font_size: 12.0,
        },
        TextLine {
            text: String::from("नमस्ते"),
            x: 10.0,
            y: 20.0,
            font_size: 12.0,
        },
    ];
    builder
        .add_text_page(Rect::new(0.0, 0.0, 100.0, 100.0), &lines)
        .expect("HarfRust and Noto need only alloc");
    assert_eq!(builder.page_count(), 1);
}

#[cfg(not(feature = "std"))]
#[test]
fn unicode_authoring_without_the_table_is_refused() {
    let mut builder = DocumentBuilder::new();
    let line = TextLine {
        text: String::from("Привет 😀"),
        x: 10.0,
        y: 10.0,
        font_size: 12.0,
    };
    let error = builder
        .add_text_page(Rect::new(0.0, 0.0, 100.0, 100.0), &[line])
        .expect_err("no bundled table");
    assert!(error.to_string().contains("Unicode"), "{error}");
    assert_eq!(builder.page_count(), 0);
}
