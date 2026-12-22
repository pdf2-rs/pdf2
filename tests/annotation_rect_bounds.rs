//! Annotation authoring refuses finite coordinates whose extent overflows.

use pdf2::{DestinationView, Document, Error, MutableDocument, Rect};

fn opened() -> Document {
    Document::open(include_bytes!("fixtures/text.pdf")).expect("open")
}

#[test]
fn annotation_rects_refuse_overflowing_extents() {
    let mut edit = MutableDocument::new(opened());
    let overflow = Rect::new(-1.0e308, 0.0, 1.0e308, 100.0);
    let color = [0.0, 0.0, 0.0];

    assert!(matches!(
        edit.add_highlight_annotation(0, overflow, color, None),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_underline_annotation(0, overflow, color, None),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_text_annotation(0, overflow, "note", color),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_free_text_annotation(0, overflow, "note", 12.0, color),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_square_annotation(0, overflow, color, None, 1.0),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_circle_annotation(0, overflow, color, None, 1.0),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_uri_link_annotation(0, overflow, "https://example.test/"),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_link_annotation_with_view(0, overflow, 0, &DestinationView::Fit),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.add_named_destination_link_annotation(0, overflow, "destination"),
        Err(Error::Malformed { .. })
    ));
    assert!(edit.changes().is_empty(), "refusals wrote no object");
}

#[test]
fn setting_an_annotation_rect_refuses_overflowing_extents() {
    let mut edit = MutableDocument::new(opened());
    edit.add_square_annotation(0, Rect::new(10.0, 10.0, 50.0, 50.0), [0.0; 3], None, 1.0)
        .expect("add annotation");
    let before = edit.save_incremental().expect("baseline save");
    let overflow = Rect::new(-1.0e308, 0.0, 1.0e308, 100.0);
    assert!(matches!(
        edit.set_page_annotation_rect(0, 0, overflow),
        Err(Error::Malformed { .. })
    ));
    assert_eq!(edit.save_incremental().expect("save after refusal"), before);
}
