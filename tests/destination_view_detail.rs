//! Exact destination view parameters (§12.3.2.2) for named, outline, link,
//! open-action and remote `/GoToR` destinations, plus authoring round-trips.

use pdf2::{
    Destination, DestinationDetail, DestinationKind, DestinationView, DestinationViewDetail,
    Document, Error, MutableDocument, NamedDestinationEntry, OutlineDestination, OutlineEntry,
    RemoteDestination,
};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn one_page(catalog_extra: &str) -> Vec<u8> {
    pdf(&[
        &format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ])
}

fn view(form: &str, args: &[Option<f64>]) -> DestinationViewDetail {
    DestinationViewDetail {
        form: form.to_owned(),
        args: args.to_vec(),
    }
}

fn expected(destination: Destination, form: &str, args: &[Option<f64>]) -> DestinationDetail {
    DestinationDetail {
        destination,
        view: view(form, args),
    }
}

#[test]
fn named_destination_details_preserve_every_view_form_and_arguments() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Xyz [3 0 R /XYZ null 20 1.5] /FitH [3 0 R /FitH 100] \
/FitBH [3 0 R /FitBH null] /FitV [3 0 R /FitV 10] \
/FitBV [3 0 R /FitBV null] /FitR [3 0 R /FitR 1 2 3 4] \
/Fit [3 0 R /Fit] /FitB [3 0 R /FitB] >>",
    ]);
    let document = Document::open(bytes).expect("opens");
    let page = Some(0);
    let cases: [(&str, DestinationKind, &str, &[Option<f64>]); 8] = [
        (
            "Xyz",
            DestinationKind::Xyz,
            "XYZ",
            &[None, Some(20.0), Some(1.5)],
        ),
        (
            "FitH",
            DestinationKind::FitHorizontally,
            "FitH",
            &[Some(100.0)],
        ),
        ("FitBH", DestinationKind::FitHorizontally, "FitBH", &[None]),
        (
            "FitV",
            DestinationKind::FitVertically,
            "FitV",
            &[Some(10.0)],
        ),
        ("FitBV", DestinationKind::FitVertically, "FitBV", &[None]),
        (
            "FitR",
            DestinationKind::FitRectangle,
            "FitR",
            &[Some(1.0), Some(2.0), Some(3.0), Some(4.0)],
        ),
        ("Fit", DestinationKind::Fit, "Fit", &[]),
        ("FitB", DestinationKind::Unknown, "FitB", &[]),
    ];
    for (name, kind, form, args) in cases {
        let detail = document
            .named_destination_detail(name)
            .expect("detail")
            .expect("present");
        assert_eq!(
            detail,
            expected(
                Destination {
                    page,
                    page_ref: Some(pdf2::ObjectId::new(3, 0)),
                    kind,
                },
                form,
                args,
            ),
            "destination {name}"
        );
    }
    assert_eq!(
        document
            .named_destination_detail("Missing")
            .expect("lookup"),
        None
    );
    // The compatibility destination reader still collapses the forms.
    let named = document
        .named_destination("FitBH")
        .expect("lookup")
        .unwrap();
    assert_eq!(named.destination.kind, DestinationKind::FitHorizontally);
}

#[test]
fn outline_and_link_destination_details_cover_local_and_remote_views() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
/Annots [7 0 R 8 0 R 9 0 R 10 0 R 11 0 R 12 0 R] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (Book) /Dest [3 0 R /FitBH 42] /First 6 0 R >>",
        "<< /Title (Child) /A << /S /GoTo /D [3 0 R /XYZ 1 null 2] >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << /S /GoTo /D [3 0 R /FitV 7] >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 5 5 10] /Dest [3 0 R /FitR 1 2 3 4] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 10 5 15] /A << /S /URI /URI (https://example.test/) >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 15 5 20] \
/A << /S /GoToR /F (other.pdf) /D [0 /FitR 5 6 7 8] >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 20 5 25] \
/A << /S /GoToR /F (other.pdf) /D /Remote >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 25 5 30] \
/A << /S /GoToR /F (other.pdf) /D [2 /FitH null] >> >>",
    ]);
    let document = Document::open(bytes).expect("opens");
    let outlines = document.outline_destinations_detail().expect("outlines");
    assert_eq!(outlines.len(), 1);
    let root = outlines[0].destination.as_ref().expect("root destination");
    assert_eq!(root.view, view("FitBH", &[Some(42.0)]));
    assert_eq!(root.destination.page, Some(0));
    assert_eq!(outlines[0].children.len(), 1);
    let child = outlines[0].children[0]
        .destination
        .as_ref()
        .expect("child destination");
    assert_eq!(child.view, view("XYZ", &[Some(1.0), None, Some(2.0)]));

    let page = document.page(0).expect("page");
    let local = document
        .link_destinations_detail_on(&page)
        .expect("local links");
    assert_eq!(local.len(), 2);
    assert_eq!(local[0].view, view("FitV", &[Some(7.0)]));
    assert_eq!(
        local[1].view,
        view("FitR", &[Some(1.0), Some(2.0), Some(3.0), Some(4.0)])
    );
    let all_local = document.link_destinations_detail().expect("all links");
    assert_eq!(all_local.len(), 2);
    assert_eq!(all_local[0].0, 0);

    let remote = document
        .link_remote_destinations_detail_on(&page)
        .expect("remote links");
    assert_eq!(remote.len(), 3);
    assert_eq!(
        remote[0].destination,
        RemoteDestination {
            page: Some(0),
            kind: DestinationKind::FitRectangle,
            name: None,
        }
    );
    assert_eq!(
        remote[0].view,
        Some(view("FitR", &[Some(5.0), Some(6.0), Some(7.0), Some(8.0)]))
    );
    assert_eq!(
        remote[1].destination,
        RemoteDestination {
            page: None,
            kind: DestinationKind::Unknown,
            name: Some("Remote".to_owned()),
        }
    );
    assert_eq!(remote[1].view, None);
    assert_eq!(
        remote[2].destination,
        RemoteDestination {
            page: Some(2),
            kind: DestinationKind::FitHorizontally,
            name: None,
        }
    );
    assert_eq!(remote[2].view, Some(view("FitH", &[None])));
    assert_eq!(
        document
            .link_remote_destinations_detail()
            .expect("all remote"),
        vec![
            (0, remote[0].clone()),
            (0, remote[1].clone()),
            (0, remote[2].clone())
        ]
    );
}

#[test]
fn open_action_destination_details_cover_local_and_remote_actions() {
    let local = Document::open(one_page("/OpenAction [3 0 R /XYZ 1 null 2]")).expect("opens");
    assert_eq!(
        local.open_action_destination_detail().expect("open action"),
        Some(expected(
            Destination {
                page: Some(0),
                page_ref: Some(pdf2::ObjectId::new(3, 0)),
                kind: DestinationKind::Xyz,
            },
            "XYZ",
            &[Some(1.0), None, Some(2.0)],
        ))
    );
    assert_eq!(
        local
            .open_action_remote_destination_detail()
            .expect("remote open action"),
        None
    );

    let remote = Document::open(one_page(
        "/OpenAction << /S /GoToR /F (remote.pdf) /D [0 /FitBV 9] >>",
    ))
    .expect("opens");
    assert_eq!(
        remote.open_action_destination_detail().expect("local"),
        None
    );
    let detail = remote
        .open_action_remote_destination_detail()
        .expect("remote")
        .expect("present");
    assert_eq!(detail.destination.page, Some(0));
    assert_eq!(detail.view, Some(view("FitBV", &[Some(9.0)])));

    let absent = Document::open(one_page("")).expect("opens");
    assert_eq!(
        absent.open_action_destination_detail().expect("local"),
        None
    );
    assert_eq!(
        absent
            .open_action_remote_destination_detail()
            .expect("remote"),
        None
    );
}

#[test]
fn malformed_view_arguments_are_refused_while_existing_destinations_resolve() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /BadFit [3 0 R /Fit 1] /BadFitH [3 0 R /FitH] \
/BadType [3 0 R /FitH (x)] /BadFitR [3 0 R /FitR 1 2 3] \
/BadFitRNull [3 0 R /FitR 1 2 3 null] /BadXyz [3 0 R /XYZ 1 2] \
/BadFitV [3 0 R /FitV 1 2] /BadFitBV [3 0 R /FitBV true] >>",
    ]);
    let document = Document::open(bytes).expect("opens");
    for name in [
        "BadFit",
        "BadFitH",
        "BadType",
        "BadFitR",
        "BadFitRNull",
        "BadXyz",
        "BadFitV",
        "BadFitBV",
    ] {
        let error = document
            .named_destination_detail(name)
            .expect_err("malformed view is refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{name}: {error:?}"
        );
    }
    // The compatibility resolver still returns its collapsed kind.
    let existing = document.named_destination("BadFitH").expect("lookup");
    assert_eq!(
        existing.expect("present").destination.kind,
        DestinationKind::FitHorizontally
    );

    let links_doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] \
/A << /S /GoToR /F (other.pdf) /D [0 /FitH] >> >>",
    ]))
    .expect("opens");
    let page = links_doc.page(0).expect("page");
    let error = links_doc
        .link_remote_destinations_detail_on(&page)
        .expect_err("malformed remote view is refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn non_finite_view_arguments_are_refused_while_finite_ones_resolve() {
    let huge = format!("{}.0", "9".repeat(400));
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        &format!(
            "<< /InfFitH [3 0 R /FitH {huge}] /NegInfXyz [3 0 R /XYZ -{huge} 0 0] \
/Zero [3 0 R /FitH 0] /Negative [3 0 R /FitH -5.5] >>"
        ),
    ]);
    let document = Document::open(bytes).expect("opens");
    for name in ["InfFitH", "NegInfXyz"] {
        let error = document
            .named_destination_detail(name)
            .expect_err("non-finite view argument is refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{name}: {error:?}"
        );
    }
    assert_eq!(
        document
            .named_destination_detail("Zero")
            .expect("lookup")
            .expect("present")
            .view,
        view("FitH", &[Some(0.0)])
    );
    assert_eq!(
        document
            .named_destination_detail("Negative")
            .expect("lookup")
            .expect("present")
            .view,
        view("FitH", &[Some(-5.5)])
    );
}

#[test]
fn unknown_view_forms_cap_trailing_arguments() {
    let at_cap = (0..16).map(|i| i.to_string()).collect::<Vec<_>>().join(" ");
    let over_cap = (0..1024)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        &format!("<< /AtCap [3 0 R /Custom {at_cap}] /OverCap [3 0 R /Custom {over_cap}] >>"),
    ]);
    let document = Document::open(bytes).expect("opens");
    let detail = document
        .named_destination_detail("AtCap")
        .expect("lookup")
        .expect("present");
    assert_eq!(detail.view.form, "Custom");
    assert_eq!(detail.view.args.len(), 16);
    let error = document
        .named_destination_detail("OverCap")
        .expect_err("over-cap unknown view is refused");
    assert!(
        matches!(error, Error::TooMany { limit: 16, .. }),
        "{error:?}"
    );
}

#[test]
fn authored_outline_and_named_destination_views_round_trip() {
    let bytes = one_page("");
    let views = [
        (DestinationView::Fit, "Fit", vec![]),
        (
            DestinationView::FitHorizontally(Some(123.5)),
            "FitH",
            vec![Some(123.5)],
        ),
        (DestinationView::FitHorizontally(None), "FitH", vec![None]),
        (
            DestinationView::FitVertically(Some(45.0)),
            "FitV",
            vec![Some(45.0)],
        ),
        (DestinationView::FitVertically(None), "FitV", vec![None]),
        (
            DestinationView::FitRectangle([1.0, 2.0, 3.0, 4.0]),
            "FitR",
            vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)],
        ),
        (
            DestinationView::Xyz {
                left: Some(10.0),
                top: None,
                zoom: Some(2.0),
            },
            "XYZ",
            vec![Some(10.0), None, Some(2.0)],
        ),
    ];
    let entries: Vec<OutlineEntry> = views
        .iter()
        .enumerate()
        .map(|(index, (view, _, _))| OutlineEntry {
            title: format!("Item {index}"),
            destination: Some(OutlineDestination {
                page: 0,
                view: view.clone(),
            }),
            open: false,
            bold: false,
            italic: false,
            children: Vec::new(),
        })
        .collect();
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_outlines(&entries).expect("writes outlines");
    edit.set_named_destination(&NamedDestinationEntry {
        name: "Named".to_owned(),
        destination: OutlineDestination {
            page: 0,
            view: DestinationView::Xyz {
                left: None,
                top: Some(3.0),
                zoom: Some(4.0),
            },
        },
    })
    .expect("writes named destination");
    let document = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
    let details = document.outline_destinations_detail().expect("reads");
    assert_eq!(details.len(), views.len());
    for (detail, (_, form, args)) in details.iter().zip(views.iter()) {
        let detail = detail.destination.as_ref().expect("destination");
        assert_eq!(detail.destination.page, Some(0));
        assert_eq!(&detail.view.form, form);
        assert_eq!(&detail.view.args, args);
    }
    let named = document
        .named_destination_detail("Named")
        .expect("reads")
        .expect("present");
    assert_eq!(named.view, view("XYZ", &[None, Some(3.0), Some(4.0)]));
}
