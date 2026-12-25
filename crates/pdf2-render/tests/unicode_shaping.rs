//! Authored OpenType shaping: exact pdf2 extraction and real rendered glyphs.

use pdf2::{Document, DocumentBuilder, Rect, TextLine};
use pdf2_render::{RenderOptions, render_page_number};

fn line(text: &str, y: f64) -> TextLine {
    TextLine {
        text: String::from(text),
        x: 56.0,
        y,
        font_size: 24.0,
    }
}

fn save(lines: &[TextLine]) -> Vec<u8> {
    let mut builder = DocumentBuilder::new();
    builder
        .add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), lines)
        .expect("text page");
    builder.save().expect("save")
}

fn content(document: &Document) -> String {
    let page = document.page(0).expect("page");
    String::from_utf8_lossy(&document.page_content(&page).expect("content")).into_owned()
}

#[test]
fn shaped_runs_extract_exactly_and_render_nonblank() {
    let bytes = save(&[
        line("مرحبا بالعالم!", 700.0),
        line("नमस्ते", 640.0),
        line("क्ष", 580.0),
    ]);
    let document = Document::open(&bytes[..]).expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("extract"),
        "مرحبا بالعالم!\nनमस्ते\nक्ष"
    );

    let content = content(&document);
    assert!(content.contains("/Pdf2NaskhArabic"), "{content}");
    assert!(content.contains("/Pdf2SansDevanagari"), "{content}");
    // Independent HarfBuzz 15.2 output for these Noto fonts: नमस्ते uses the
    // uni0938094D half-form (GID 256) plus uni0924 (GID 71), and क्ष is the
    // single uni0915094D0937 ligature (GID 90), not isolated base letters.
    assert!(content.contains("<0100> Tj"), "{content}");
    assert!(content.contains("<0047> Tj"), "{content}");
    assert!(content.contains("<005A> Tj"), "{content}");

    let rendered = render_page_number(
        &document,
        0,
        &RenderOptions {
            scale: 2.0,
            ..RenderOptions::default()
        },
    )
    .expect("render");
    assert!(!rendered.canvas.is_blank());
    assert_eq!(rendered.report.unsupported_total(), 0);
    assert!(rendered.report.painted > 0);
    let nonwhite = rendered
        .canvas
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3] != [255, 255, 255])
        .count();
    assert!(nonwhite > 100, "only {nonwhite} non-white pixels");
}

#[test]
fn mixed_page_preserves_the_helvetica_line_byte_for_byte() {
    let ascii = line("Hello from Helvetica", 700.0);
    let ascii_bytes = save(std::slice::from_ref(&ascii));
    let ascii_document = Document::open(&ascii_bytes[..]).expect("open ASCII");
    let ascii_content = content(&ascii_document);

    let mixed_bytes = save(&[ascii, line("مرحبا", 640.0), line("नमस्ते", 580.0)]);
    let mixed_document = Document::open(&mixed_bytes[..]).expect("open mixed");
    let mixed_content = content(&mixed_document);
    assert!(
        mixed_content.starts_with(&ascii_content),
        "Helvetica operator changed:\nASCII: {ascii_content:?}\nMixed: {mixed_content:?}"
    );
    let page = mixed_document.page(0).expect("page");
    assert_eq!(
        mixed_document.extract_text(&page).expect("extract mixed"),
        "Hello from Helvetica\nمرحبا\nनमस्ते"
    );
}
