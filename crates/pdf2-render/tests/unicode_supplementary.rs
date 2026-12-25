//! Supplementary-plane Unicode authoring survives saving, rendering and extraction.

use pdf2::{Document, DocumentBuilder, Rect, TextLine, unicode_text_width};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn save_render_extract(text: &str) -> (String, RenderedPage) {
    let mut builder = DocumentBuilder::new();
    builder
        .add_text_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            &[TextLine {
                text: text.to_owned(),
                x: 20.0,
                y: 100.0,
                font_size: 32.0,
            }],
        )
        .expect("author text page");
    let bytes = builder.save().expect("save");
    let document = Document::open(&bytes[..]).expect("reopen");
    let page = document.page(0).expect("page");
    let extracted = document.extract_text(&page).expect("extract");
    let rendered = render_page_number(
        &document,
        0,
        &RenderOptions {
            scale: 2.0,
            ..RenderOptions::default()
        },
    )
    .expect("render");
    (extracted, rendered)
}

fn ink(rendered: &RenderedPage) -> usize {
    rendered
        .canvas
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| **pixel != [255, 255, 255, 255])
        .count()
}

#[test]
fn covered_supplementary_glyphs_have_distinct_ink_and_exact_text() {
    let cases = [('😀', 20.0), ('𠀀', 20.0), ('𐐀', 10.0)];
    let mut rasters = Vec::new();
    for (character, expected_width) in cases {
        let text = character.to_string();
        assert_eq!(unicode_text_width(&text, 20.0), expected_width);
        let (extracted, rendered) = save_render_extract(&text);
        assert_eq!(extracted, text, "U+{:04X} extraction", character as u32);
        assert!(
            ink(&rendered) > 0,
            "U+{:04X} rendered blank",
            character as u32
        );
        assert_eq!(rendered.report.unsupported_total(), 0);
        rasters.push(rendered.canvas.pixels().to_vec());
    }
    assert_ne!(rasters[0], rasters[1], "emoji and CJK used the same glyph");
    assert_ne!(
        rasters[0], rasters[2],
        "emoji and Deseret used the same glyph"
    );
    assert_ne!(
        rasters[1], rasters[2],
        "CJK and Deseret used the same glyph"
    );
}

#[test]
fn emoji_modifier_sequence_is_refused_instead_of_dropping_appearance() {
    let mut builder = DocumentBuilder::new();
    let error = builder
        .add_text_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            &[TextLine {
                text: String::from("😀\u{1F3FD}\u{E0100}"),
                x: 20.0,
                y: 100.0,
                font_size: 32.0,
            }],
        )
        .expect_err("modifier appearance must not be silently dropped");
    assert!(matches!(
        error,
        pdf2::Error::Unsupported {
            what: "emoji modifier sequences without a shaped emoji font"
        }
    ));
    assert_eq!(builder.page_count(), 0);
}

#[test]
fn uncovered_supplementary_code_point_uses_the_replacement_glyph() {
    let uncovered = '\u{10FFFF}'.to_string();
    let (extracted, rendered) = save_render_extract(&uncovered);
    let (replacement_text, replacement) = save_render_extract("\u{FFFD}");

    // The visual fallback is U+FFFD; logical text remains the original character.
    assert_eq!(extracted, uncovered);
    assert_eq!(replacement_text, "\u{FFFD}");
    assert!(ink(&rendered) > 0, "replacement glyph rendered blank");
    assert_eq!(rendered.canvas.pixels(), replacement.canvas.pixels());
    assert_eq!(
        unicode_text_width(&uncovered, 20.0),
        unicode_text_width("\u{FFFD}", 20.0)
    );
}
