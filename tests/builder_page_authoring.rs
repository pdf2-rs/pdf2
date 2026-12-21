//! New-document authoring through `DocumentBuilder`: catalog page mode and
//! layout, page rotation and page boxes round-trip and refuse invalid input.

use pdf2::{Document, DocumentBuilder, Error, PageLabelRange, Rect};

fn builder_with_two_pages() -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 300.0), Vec::new());
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 300.0), Vec::new());
    builder
}

#[test]
fn document_page_mode_and_layout_round_trip_clear_and_refuse_unknown() {
    let mut builder = builder_with_two_pages();
    builder
        .set_document_page_mode(Some("UseOutlines"))
        .expect("set page mode");
    builder
        .set_document_page_layout(Some("TwoColumnLeft"))
        .expect("set page layout");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.document_page_mode().expect("mode"),
        Some("UseOutlines".to_owned())
    );
    assert_eq!(
        reopened.document_page_layout().expect("layout"),
        Some("TwoColumnLeft".to_owned())
    );

    assert!(matches!(
        builder.set_document_page_mode(Some("Bogus")),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        builder.set_document_page_layout(Some("Bogus")),
        Err(Error::Malformed { .. })
    ));
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.document_page_mode().expect("mode"),
        Some("UseOutlines".to_owned()),
        "a refused mode leaves the previous value"
    );
    assert_eq!(
        reopened.document_page_layout().expect("layout"),
        Some("TwoColumnLeft".to_owned()),
        "a refused layout leaves the previous value"
    );

    builder.set_document_page_mode(None).expect("clear mode");
    builder
        .set_document_page_layout(None)
        .expect("clear layout");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(reopened.document_page_mode().expect("mode"), None);
    assert_eq!(reopened.document_page_layout().expect("layout"), None);
}

#[test]
fn page_rotation_round_trips_normalised_and_refuses_bad_values() {
    let mut builder = builder_with_two_pages();
    builder.set_page_rotation(1, -90).expect("rotate page 2");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let pages = reopened.pages().expect("pages");
    assert_eq!(pages[0].rotate, 0);
    assert_eq!(pages[1].rotate, 270);

    assert!(matches!(
        builder.set_page_rotation(0, 45),
        Err(Error::Malformed { .. })
    ));
    assert!(builder.set_page_rotation(2, 90).is_err());
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let pages = reopened.pages().expect("pages");
    assert_eq!(pages[0].rotate, 0, "refused rotation leaves page 1");
    assert_eq!(pages[1].rotate, 270, "refused rotation leaves page 2");
}

#[test]
fn page_boxes_round_trip_validate_and_preserve_refusals() {
    let mut builder = builder_with_two_pages();
    let media = Rect::new(10.0, 20.0, 210.0, 320.0);
    let crop = Rect::new(20.0, 30.0, 190.0, 300.0);
    let trim = Rect::new(30.0, 40.0, 180.0, 290.0);
    let bleed = Rect::new(15.0, 25.0, 195.0, 305.0);
    let art = Rect::new(25.0, 35.0, 185.0, 295.0);
    builder.set_page_media_box(0, media).expect("media box");
    builder.set_page_crop_box(0, crop).expect("crop box");
    builder.set_page_trim_box(0, trim).expect("trim box");
    builder.set_page_bleed_box(0, bleed).expect("bleed box");
    builder.set_page_art_box(0, art).expect("art box");
    // Reversed corners are normalised through Rect::new.
    builder
        .set_page_crop_box(1, Rect::new(90.0, 100.0, 10.0, 20.0))
        .expect("reversed crop box");

    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let pages = reopened.pages().expect("pages");
    let boxes = reopened.page_boxes(&pages[0]).expect("boxes");
    assert_eq!(boxes.media_box, Some(media));
    assert_eq!(boxes.crop_box, Some(crop));
    assert_eq!(boxes.trim_box, Some(trim));
    assert_eq!(boxes.bleed_box, Some(bleed));
    assert_eq!(boxes.art_box, Some(art));
    let reversed = reopened.page_boxes(&pages[1]).expect("boxes");
    assert_eq!(reversed.crop_box, Some(Rect::new(10.0, 20.0, 90.0, 100.0)));

    let nan = Rect {
        x0: f64::NAN,
        y0: 0.0,
        x1: 10.0,
        y1: 10.0,
    };
    assert!(matches!(
        builder.set_page_media_box(0, nan),
        Err(Error::Malformed { .. })
    ));
    assert!(builder.set_page_crop_box(5, crop).is_err());
    assert!(builder.set_page_trim_box(5, trim).is_err());
    assert!(builder.set_page_bleed_box(5, bleed).is_err());
    assert!(builder.set_page_art_box(5, art).is_err());

    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let pages = reopened.pages().expect("pages");
    let boxes = reopened.page_boxes(&pages[0]).expect("boxes");
    assert_eq!(
        boxes.media_box,
        Some(media),
        "refused media box leaves the previous value"
    );
    assert_eq!(
        boxes.crop_box,
        Some(crop),
        "out-of-range page leaves page 1 unchanged"
    );
}

#[test]
fn clear_page_labels_removes_authored_labels() {
    let mut builder = builder_with_two_pages();
    builder
        .set_page_labels(&[PageLabelRange {
            start: 0,
            style: Some("D".to_owned()),
            prefix: Some("p-".to_owned()),
            first: 1,
        }])
        .expect("set labels");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.page_labels().expect("labels"),
        vec!["p-1".to_owned(), "p-2".to_owned()]
    );

    builder.clear_page_labels().expect("clear labels");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert!(reopened.page_labels().expect("labels").is_empty());
    assert!(
        !reopened
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"PageLabels")
    );
}

#[test]
fn encrypted_builder_keeps_page_geometry_and_catalog_mode_readable() {
    let mut builder = builder_with_two_pages();
    builder
        .set_document_page_mode(Some("FullScreen"))
        .expect("mode");
    builder.set_page_rotation(0, 90).expect("rotate");
    builder
        .set_page_crop_box(0, Rect::new(5.0, 5.0, 195.0, 295.0))
        .expect("crop");
    builder.encrypt(b"user", b"owner", -4);
    let bytes = builder.save().expect("save encrypted");
    let reopened = Document::open_with_password(bytes, b"user").expect("reopen encrypted");
    assert_eq!(
        reopened.document_page_mode().expect("mode"),
        Some("FullScreen".to_owned())
    );
    let pages = reopened.pages().expect("pages");
    assert_eq!(pages[0].rotate, 90);
    assert_eq!(
        reopened.page_boxes(&pages[0]).expect("boxes").crop_box,
        Some(Rect::new(5.0, 5.0, 195.0, 295.0))
    );
}
