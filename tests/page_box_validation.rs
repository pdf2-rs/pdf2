//! Page box authoring refuses non-finite coordinates and overflowing extents.

use pdf2::{Document, DocumentBuilder, Error, MutableDocument, Rect};

fn opened() -> Document {
    Document::open(include_bytes!("fixtures/text.pdf")).expect("open")
}

#[test]
fn mutable_page_boxes_refuse_non_finite_and_overflowing_rects() {
    let mut edit = MutableDocument::new(opened());
    let nan = Rect::new(f64::NAN, 0.0, 100.0, 100.0);
    let overflow = Rect::new(-1.0e308, 0.0, 1.0e308, 100.0);
    for key in 0..5 {
        let rect = if key % 2 == 0 { nan } else { overflow };
        let result = match key {
            0 => edit.set_page_media_box(0, rect),
            1 => edit.set_page_crop_box(0, rect),
            2 => edit.set_page_trim_box(0, rect),
            3 => edit.set_page_bleed_box(0, rect),
            _ => edit.set_page_art_box(0, rect),
        };
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "box {key} must be refused"
        );
    }
    assert!(edit.changes().is_empty(), "refusals wrote no object");
    edit.set_page_media_box(0, Rect::new(0.0, 0.0, 200.0, 300.0))
        .expect("finite box");
}

#[test]
fn builder_page_boxes_refuse_overflowing_extents() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 100.0), Vec::new());
    let before = builder.save().expect("baseline");
    let overflow = Rect::new(-1.0e308, 0.0, 1.0e308, 100.0);
    assert!(matches!(
        builder.set_page_media_box(0, overflow),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        builder.set_page_crop_box(0, Rect::new(0.0, 0.0, f64::INFINITY, 1.0)),
        Err(Error::Malformed { .. })
    ));
    assert_eq!(builder.save().expect("save after refusal"), before);
}
