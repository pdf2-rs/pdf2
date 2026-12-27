//! New-document annotation authoring through `DocumentBuilder`: URI and page
//! links plus markup and shape annotations round-trip through `Document::open`,
//! and invalid input is refused without changing the builder.

use pdf2::{DestinationKind, DestinationView, Document, DocumentBuilder, Error, LinkAction, Rect};

fn builder_with_two_pages() -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    builder.add_page(
        Rect::new(0.0, 0.0, 320.0, 320.0),
        "BT /F1 12 Tf 10 300 Td (One) Tj ET",
    );
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), Vec::new());
    builder
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
    Rect::new(x0, y0, x1, y1)
}

#[test]
fn builder_annotations_round_trip_with_actions_and_generated_appearances() {
    let mut builder = builder_with_two_pages();
    let uri = builder
        .add_uri_link_annotation(
            0,
            rect(10.0, 280.0, 100.0, 300.0),
            "https://example.com/docs",
        )
        .expect("URI link");
    let goto = builder
        .add_link_annotation_with_view(
            0,
            rect(110.0, 280.0, 180.0, 300.0),
            1,
            &DestinationView::Xyz {
                left: Some(5.0),
                top: Some(190.0),
                zoom: Some(1.5),
            },
        )
        .expect("GoTo link");
    let highlight = builder
        .add_highlight_annotation(
            0,
            rect(10.0, 240.0, 80.0, 270.0),
            [1.0, 0.0, 0.0],
            Some("highlight note"),
        )
        .expect("highlight");
    let underline = builder
        .add_underline_annotation(0, rect(100.0, 240.0, 180.0, 270.0), [0.0, 0.0, 1.0], None)
        .expect("underline");
    let strikeout = builder
        .add_strikeout_annotation(
            0,
            rect(200.0, 240.0, 280.0, 270.0),
            [0.0, 0.5, 0.0],
            Some("strike note"),
        )
        .expect("strikeout");
    let squiggly = builder
        .add_squiggly_annotation(0, rect(10.0, 200.0, 90.0, 230.0), [0.5, 0.0, 0.5], None)
        .expect("squiggly");
    let square = builder
        .add_square_annotation(
            0,
            rect(230.0, 190.0, 290.0, 230.0),
            [0.0, 0.0, 1.0],
            None,
            2.0,
        )
        .expect("square");
    let circle = builder
        .add_circle_annotation(
            0,
            rect(10.0, 120.0, 80.0, 180.0),
            [0.0, 1.0, 0.0],
            Some([1.0, 1.0, 0.0]),
            2.0,
        )
        .expect("circle");
    let page_two = builder
        .add_link_annotation(1, rect(20.0, 20.0, 80.0, 40.0), 0)
        .expect("page two link");
    for id in [
        uri, goto, highlight, underline, strikeout, squiggly, square, circle, page_two,
    ] {
        assert_eq!(id.generation, 0);
    }

    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let pages = reopened.pages().expect("pages");
    let first = reopened
        .annotations_on(&pages[0])
        .expect("page 1 annotations");
    assert_eq!(first.len(), 8);
    let subtypes: Vec<&str> = first
        .iter()
        .map(|annotation| annotation.subtype.as_str())
        .collect();
    assert_eq!(
        subtypes,
        [
            "Link",
            "Link",
            "Highlight",
            "Underline",
            "StrikeOut",
            "Squiggly",
            "Square",
            "Circle"
        ]
    );
    assert_eq!(first[0].rect, rect(10.0, 280.0, 100.0, 300.0));
    assert_eq!(first[1].rect, rect(110.0, 280.0, 180.0, 300.0));
    assert_eq!(first[0].flags, 0, "link annotations carry no print flag");
    assert_eq!(first[1].flags, 0);
    for annotation in &first[2..] {
        assert_eq!(annotation.flags, 4, "generated markup/shape is printable");
    }
    assert_eq!(first[2].contents.as_deref(), Some("highlight note"));
    assert_eq!(first[3].contents, None);
    assert_eq!(first[4].contents.as_deref(), Some("strike note"));
    assert_eq!(first[2].rect, rect(10.0, 240.0, 80.0, 270.0));
    assert_eq!(first[4].rect, rect(200.0, 240.0, 280.0, 270.0));
    assert_eq!(first[6].rect, rect(230.0, 190.0, 290.0, 230.0));
    assert_eq!(first[7].rect, rect(10.0, 120.0, 80.0, 180.0));

    let links = reopened.links_on(&pages[0]).expect("page 1 links");
    assert_eq!(links.len(), 2);
    assert_eq!(
        links[0].action,
        LinkAction::Uri("https://example.com/docs".to_owned())
    );
    let LinkAction::GoTo(destination) = &links[1].action else {
        panic!("second link should be a GoTo destination");
    };
    assert_eq!(destination.page, Some(1));
    assert_eq!(destination.kind, DestinationKind::Xyz);
    assert_eq!(links[0].rect, rect(10.0, 280.0, 100.0, 300.0));
    assert_eq!(links[1].rect, rect(110.0, 280.0, 180.0, 300.0));

    let second = reopened
        .annotations_on(&pages[1])
        .expect("page 2 annotations");
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].subtype, "Link");
    let links = reopened.links_on(&pages[1]).expect("page 2 links");
    assert_eq!(links.len(), 1);
    let LinkAction::GoTo(destination) = &links[0].action else {
        panic!("page two link should be a GoTo destination");
    };
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, DestinationKind::Fit);
}

#[test]
fn refused_builder_annotations_leave_the_builder_byte_identical() {
    let mut builder = builder_with_two_pages();
    builder
        .add_highlight_annotation(
            0,
            rect(10.0, 240.0, 80.0, 270.0),
            [1.0, 0.0, 0.0],
            Some("existing"),
        )
        .expect("seed annotation");
    let before = builder.save().expect("save before refusals");
    let good = rect(10.0, 10.0, 50.0, 50.0);
    let nan = Rect {
        x0: f64::NAN,
        y0: 0.0,
        x1: 10.0,
        y1: 10.0,
    };
    let flat = rect(10.0, 10.0, 10.0, 50.0);
    let long = "x".repeat(4097);

    let cases: Vec<Result<_, Error>> = vec![
        builder.add_uri_link_annotation(5, good, "https://example.com"),
        builder.add_uri_link_annotation(0, nan, "https://example.com"),
        builder.add_uri_link_annotation(0, good, &long),
        builder.add_link_annotation(0, good, 5),
        builder.add_link_annotation_with_view(
            0,
            good,
            1,
            &DestinationView::Xyz {
                left: Some(f64::INFINITY),
                top: None,
                zoom: None,
            },
        ),
        builder.add_highlight_annotation(0, flat, [1.0, 0.0, 0.0], None),
        builder.add_highlight_annotation(0, good, [2.0, 0.0, 0.0], None),
        builder.add_highlight_annotation(0, good, [1.0, 0.0, 0.0], Some(&long)),
        builder.add_underline_annotation(0, nan, [1.0, 0.0, 0.0], None),
        builder.add_strikeout_annotation(0, good, [0.0, -0.1, 0.0], None),
        builder.add_squiggly_annotation(0, good, [0.0, 0.0, 1.0], Some(&long)),
        builder.add_square_annotation(0, good, [0.0, 0.0, 1.0], None, 0.0),
        builder.add_square_annotation(0, good, [0.0, 0.0, 1.0], Some([0.0, 1.5, 0.0]), 2.0),
        builder.add_circle_annotation(0, good, [0.0, 0.0, 1.0], None, f64::INFINITY),
    ];
    for (index, result) in cases.iter().enumerate() {
        assert!(result.is_err(), "refusal case {index} should be refused");
    }
    assert!(
        matches!(cases[2], Err(Error::TooMany { .. })),
        "long URI reports the text cap"
    );
    assert!(
        matches!(cases[7], Err(Error::TooMany { .. })),
        "long contents reports the text cap"
    );
    assert_eq!(
        builder.save().expect("save after refusals"),
        before,
        "refused annotations leave pages, objects and bytes unchanged"
    );

    builder
        .add_square_annotation(0, good, [0.0, 0.0, 1.0], None, 2.0)
        .expect("builder still accepts annotations after refusals");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let pages = reopened.pages().expect("pages");
    assert_eq!(
        reopened
            .annotations_on(&pages[0])
            .expect("annotations")
            .len(),
        2
    );
}
