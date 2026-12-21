use pdf2::{DestinationView, Document, Error, MutableDocument, Rect};

#[test]
fn uri_link_annotation_round_trips() {
    let base = pdf2::Document::open(include_bytes!("fixtures/text.pdf")).expect("opens");
    let mut edit = pdf2::MutableDocument::new(base);
    let id = edit
        .add_uri_link_annotation(
            0,
            pdf2::Rect::new(20.0, 30.0, 10.0, 5.0),
            "https://example.test/",
        )
        .expect("add");
    assert!(id.number > 0);
    let saved = edit.save_incremental().expect("save");
    let document = pdf2::Document::open(saved).expect("reopens");
    let page = document.page(0).expect("page");
    let links = document.links_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].rect, pdf2::Rect::new(10.0, 5.0, 20.0, 30.0));
    assert!(
        matches!(&links[0].action, pdf2::LinkAction::Uri(uri) if uri == "https://example.test/")
    );
}

#[test]
fn refused_link_additions_leave_the_overlay_untouched() {
    let base = Document::open(include_bytes!("fixtures/text.pdf")).expect("opens");
    let mut edit = MutableDocument::new(base);
    let before = edit.changes().len();
    let next = edit.next_object();
    let rect = Rect::new(10.0, 10.0, 20.0, 20.0);
    assert!(
        edit.add_uri_link_annotation(9, rect, "https://example.test/")
            .is_err(),
        "out-of-range page"
    );
    assert!(
        edit.add_link_annotation_with_view(9, rect, 0, &DestinationView::Fit)
            .is_err(),
        "out-of-range page"
    );
    let long = "x".repeat(4097);
    assert!(matches!(
        edit.add_uri_link_annotation(0, rect, &long),
        Err(Error::TooMany { .. })
    ));
    let non_finite = Rect {
        x0: f64::NAN,
        y0: 0.0,
        x1: 10.0,
        y1: 10.0,
    };
    assert!(
        edit.add_uri_link_annotation(0, non_finite, "https://example.test/")
            .is_err()
    );
    assert!(
        edit.add_link_annotation_with_view(0, non_finite, 0, &DestinationView::Fit)
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "refusals add no objects");
    assert_eq!(
        edit.next_object(),
        next,
        "refusals consume no object numbers"
    );
}
