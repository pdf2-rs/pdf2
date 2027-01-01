//! Single-pass page link details: action steps, `/Next` chains, local and
//! remote destination views, and their error precedence.

use pdf2::{
    Action, ActionDetail, ActionStep, Destination, DestinationDetail, DestinationKind,
    DestinationViewDetail, Document, Error, LinkDetailView, ObjectId, Rect, RemoteDestination,
    RemoteDestinationDetail,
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

fn view(form: &str, args: &[Option<f64>]) -> DestinationViewDetail {
    DestinationViewDetail {
        form: form.to_owned(),
        args: args.to_vec(),
    }
}

fn uri_step(uri: &str) -> ActionStep {
    ActionStep {
        action: ActionDetail::Action(Action::Uri(uri.to_owned())),
        next: Vec::new(),
    }
}

fn named_step(name: &str) -> ActionStep {
    ActionStep {
        action: ActionDetail::Action(Action::Named(name.to_owned())),
        next: Vec::new(),
    }
}

fn mixed_links() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
/Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R \
<< /Type /Annot /Subtype /Link /Rect [60 0 70 10] \
/A << /S /Named /N /LastPage >> >>] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (goto) \
/A << /S /GoTo /D [3 0 R /XYZ 1 null 2] \
/Next << /S /URI /URI (https://after-goto.example) >> >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /Dest [3 0 R /FitR 1 2 3 4] >>",
        "<< /Type /Annot /Subtype /Link /Rect [20 0 30 10] /Contents 11 0 R \
/A << /S /URI /URI (https://plain.example) /Next 10 0 R >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [30 0 40 10] \
/A << /S /GoToR /F (other.pdf) /D [0 /FitH 100] /NewWindow true >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [40 0 50 10] \
/A << /S /GoToR /F (other.pdf) /D /Remote >> >>",
        "<< /Type /Annot /Subtype /Text /Rect [50 0 60 10] >>",
        "<< /S /Named /N /FirstPage >>",
        "(uri contents)",
    ])
}

#[test]
fn mixed_links_read_actions_and_local_and_remote_views_in_order() {
    let document = Document::open(mixed_links()).expect("opens");
    let page = document.page(0).expect("page");
    let details = document
        .link_details_with_views_on(&page)
        .expect("link details");
    assert_eq!(details.len(), 6);

    let local_destination = Destination {
        page: Some(0),
        page_ref: Some(ObjectId::new(3, 0)),
        kind: DestinationKind::Xyz,
    };
    assert_eq!(
        details[0],
        LinkDetailView {
            link: pdf2::LinkActionStep {
                id: Some(ObjectId::new(4, 0)),
                rect: Rect::new(0.0, 0.0, 10.0, 10.0),
                action: ActionStep {
                    action: ActionDetail::Action(Action::GoTo(local_destination.clone())),
                    next: vec![uri_step("https://after-goto.example")],
                },
                contents: Some("goto".to_owned()),
            },
            local: Some(DestinationDetail {
                destination: local_destination,
                view: view("XYZ", &[Some(1.0), None, Some(2.0)]),
            }),
            remote: None,
        }
    );

    assert_eq!(details[1].link.id, Some(ObjectId::new(5, 0)));
    assert!(matches!(
        details[1].link.action.action,
        ActionDetail::Action(Action::GoTo(Destination {
            kind: DestinationKind::FitRectangle,
            ..
        }))
    ));
    assert_eq!(
        details[1].local.as_ref().map(|detail| &detail.view),
        Some(&view("FitR", &[Some(1.0), Some(2.0), Some(3.0), Some(4.0)]))
    );
    assert_eq!(details[1].remote, None);

    assert_eq!(details[2].link.id, Some(ObjectId::new(6, 0)));
    assert_eq!(
        details[2].link.action,
        ActionStep {
            action: ActionDetail::Action(Action::Uri("https://plain.example".to_owned())),
            next: vec![named_step("FirstPage")],
        }
    );
    assert_eq!(details[2].link.contents.as_deref(), Some("uri contents"));
    assert_eq!(details[2].local, None);
    assert_eq!(details[2].remote, None);

    let remote_fit = RemoteDestination {
        page: Some(0),
        kind: DestinationKind::FitHorizontally,
        name: None,
    };
    assert_eq!(
        details[3].link.action,
        ActionStep {
            action: ActionDetail::Action(Action::GoToR {
                file: "other.pdf".to_owned(),
                destination: remote_fit.clone(),
                new_window: true,
            }),
            next: Vec::new(),
        }
    );
    assert_eq!(details[3].local, None);
    assert_eq!(
        details[3].remote,
        Some(RemoteDestinationDetail {
            destination: remote_fit,
            view: Some(view("FitH", &[Some(100.0)])),
        })
    );

    let remote_named = RemoteDestination {
        page: None,
        kind: DestinationKind::Unknown,
        name: Some("Remote".to_owned()),
    };
    assert_eq!(
        details[4].link.action.action,
        ActionDetail::Action(Action::GoToR {
            file: "other.pdf".to_owned(),
            destination: remote_named.clone(),
            new_window: false,
        })
    );
    assert_eq!(details[4].local, None);
    assert_eq!(
        details[4].remote,
        Some(RemoteDestinationDetail {
            destination: remote_named,
            view: None,
        })
    );

    assert_eq!(details[5].link.id, None);
    assert_eq!(details[5].link.rect, Rect::new(60.0, 0.0, 70.0, 10.0));
    assert_eq!(
        details[5].link.action,
        ActionStep {
            action: ActionDetail::Action(Action::Named("LastPage".to_owned())),
            next: Vec::new(),
        }
    );
    assert_eq!(details[5].local, None);
    assert_eq!(details[5].remote, None);

    assert_eq!(
        details
            .iter()
            .map(|detail| detail.link.clone())
            .collect::<Vec<_>>(),
        document
            .link_actions_with_next_on(&page)
            .expect("action steps")
    );
    assert_eq!(
        details
            .iter()
            .filter_map(|detail| detail.local.clone())
            .collect::<Vec<_>>(),
        document
            .link_destinations_detail_on(&page)
            .expect("local details")
    );
    assert_eq!(
        details
            .iter()
            .filter_map(|detail| detail.remote.clone())
            .collect::<Vec<_>>(),
        document
            .link_remote_destinations_detail_on(&page)
            .expect("remote details")
    );
}

fn malformed_chain_page(local: bool) -> Vec<u8> {
    let first = if local {
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
/A << /S /GoTo /D [3 0 R /FitH] >> >>"
    } else {
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
/A << /S /GoToR /F (other.pdf) /D [0 /FitH] >> >>"
    };
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        first,
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] \
/A << /S /URI /URI (https://bad.example) /Next 5 >> >>",
    ])
}

#[test]
fn action_errors_precede_local_and_remote_destination_errors() {
    for local in [true, false] {
        let document = Document::open(malformed_chain_page(local)).expect("opens");
        let page = document.page(0).expect("page");
        let error = document
            .link_details_with_views_on(&page)
            .expect_err("action error wins");
        assert!(
            error
                .to_string()
                .contains("/Next is not an action dictionary or array"),
            "{error}"
        );
    }
}

#[test]
fn local_errors_precede_remote_errors_and_each_keeps_annotation_order() {
    let local_over_remote = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
/A << /S /GoToR /F (other.pdf) /D [0 /Weird 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17] >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] \
/A << /S /GoTo /D [3 0 R /FitH] >> >>",
    ]);
    let document = Document::open(local_over_remote).expect("opens");
    let page = document.page(0).expect("page");
    let error = document
        .link_details_with_views_on(&page)
        .expect_err("local error wins over earlier remote error");
    assert!(
        matches!(error, Error::Malformed { .. }) && error.to_string().contains("wrong number"),
        "{error:?}"
    );

    let local_order = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
/A << /S /GoTo /D [3 0 R /Weird 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17] >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] \
/A << /S /GoTo /D [3 0 R /FitH] >> >>",
    ]);
    let document = Document::open(local_order).expect("opens");
    let page = document.page(0).expect("page");
    let error = document
        .link_details_with_views_on(&page)
        .expect_err("first local error wins");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a destination view's arguments",
                limit: 16
            }
        ),
        "{error:?}"
    );

    let remote_order = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
/A << /S /GoToR /F (other.pdf) /D [0 /Weird 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17] >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] \
/A << /S /GoToR /F (other.pdf) /D [0 /FitH] >> >>",
    ]);
    let document = Document::open(remote_order).expect("opens");
    let page = document.page(0).expect("page");
    let error = document
        .link_details_with_views_on(&page)
        .expect_err("first remote error wins");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a destination view's arguments",
                limit: 16
            }
        ),
        "{error:?}"
    );
}
