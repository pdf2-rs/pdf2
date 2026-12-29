//! `/GoToE` and `/GoToDp` action reads (§12.6.4.4, §12.6.4.5): target chains,
//! malformed fallbacks, bounded depth/cycles and compatibility APIs.

use pdf2::{
    Action, ActionDetail, DestinationKind, Document, Error, GoToERelationship,
    GoToETargetAnnotation, GoToETargetPage, RemoteDestination,
};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn one_link(action: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << {action} >> >>"),
    ]))
    .expect("opens")
}

fn only_detail(document: &Document) -> ActionDetail {
    let page = document.page(0).expect("page");
    let links = document.link_actions_detail_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    links[0].action.clone()
}

#[test]
fn goto_e_target_chain_writes_and_reads_each_target_form() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A 5 0 R >>".into(),
        "<< /S /GoToE /F (embedded.pdf) /D [2 /FitH 0] /NewWindow true /T 6 0 R >>".into(),
        "<< /R /C /N (Embedded) /T 7 0 R >>".into(),
        "<< /R /P /T 8 0 R >>".into(),
        "<< /R /C /P 3 /A 1 >>".into(),
    ]))
    .expect("opens");
    let page = document.page(0).expect("page");
    let action = &document.link_actions_detail_on(&page).expect("links")[0].action;
    let ActionDetail::GoToE {
        file,
        destination,
        new_window,
        target,
    } = action
    else {
        panic!("expected GoToE, got {action:?}");
    };
    assert_eq!(file, "embedded.pdf");
    assert_eq!(
        *destination,
        RemoteDestination {
            page: Some(2),
            kind: DestinationKind::FitHorizontally,
            name: None,
        }
    );
    assert!(*new_window);
    let child = target.as_ref().expect("root target");
    assert_eq!(child.relationship, GoToERelationship::Child);
    assert_eq!(child.name.as_deref(), Some("Embedded"));
    let parent = child.target.as_ref().expect("nested target");
    assert_eq!(parent.relationship, GoToERelationship::Parent);
    assert!(parent.name.is_none() && parent.page.is_none() && parent.annotation.is_none());
    let leaf = parent.target.as_ref().expect("leaf target");
    assert_eq!(leaf.relationship, GoToERelationship::Child);
    assert_eq!(leaf.page, Some(GoToETargetPage::Page(3)));
    assert_eq!(leaf.annotation, Some(GoToETargetAnnotation::Index(1)));
    assert!(leaf.target.is_none());
}

#[test]
fn malformed_goto_e_and_goto_dp_fall_back_without_misreading() {
    assert_eq!(
        only_detail(&one_link("/S /GoToE /D 0")),
        ActionDetail::Action(Action::Other("gotoe"))
    );
    assert_eq!(
        only_detail(&one_link("/S /GoToE /F (x.pdf)")),
        ActionDetail::Action(Action::Other("gotoe"))
    );
    assert_eq!(
        only_detail(&one_link("/S /GoToE /F (x.pdf) /D 0 /T << /R /C >>")),
        ActionDetail::Action(Action::Other("gotoe"))
    );
    assert_eq!(
        only_detail(&one_link(
            "/S /GoToE /F (x.pdf) /D 0 /T << /R /P /N (extra) >>"
        )),
        ActionDetail::Action(Action::Other("gotoe"))
    );
    assert_eq!(
        only_detail(&one_link("/S /GoToDp")),
        ActionDetail::Action(Action::Other("gotodp"))
    );
    assert_eq!(
        only_detail(&one_link("/S /GoToDp /Dp << /Type /DPart >>")),
        ActionDetail::Action(Action::Other("gotodp"))
    );
    let untyped = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /DPartRoot << /DPartRootNode 4 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R] >>".into(),
        "<< /Type /Thing >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << /S /GoToDp /Dp 4 0 R >> >>".into(),
    ]))
    .expect("opens");
    assert_eq!(
        only_detail(&untyped),
        ActionDetail::Action(Action::Other("gotodp"))
    );
    let undeclared = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R] >>".into(),
        "<< /Type /DPart >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << /S /GoToDp /Dp 4 0 R >> >>".into(),
    ]))
    .expect("opens");
    assert_eq!(
        only_detail(&undeclared),
        ActionDetail::Action(Action::Other("gotodp"))
    );
}

fn chain_pdf(nodes: usize, cyclic: bool) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A 5 0 R >>".to_owned(),
        "<< /S /GoToE /F (x.pdf) /D 0 /T 6 0 R >>".to_owned(),
    ];
    for index in 0..nodes {
        let id = 6 + index;
        let next = if index + 1 < nodes {
            format!("/T {} 0 R", id + 1)
        } else if cyclic {
            "/T 6 0 R".to_owned()
        } else {
            String::new()
        };
        objects.push(format!("<< /R /P {next} >>"));
    }
    pdf(&objects)
}

#[test]
fn goto_e_target_chain_is_bounded_and_refuses_cycles() {
    let deep = Document::open(chain_pdf(65, false)).expect("opens");
    let page = deep.page(0).expect("page");
    let error = deep
        .link_actions_detail_on(&page)
        .expect_err("chain past 64");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a /GoToE action's /T chain",
                limit: 64
            }
        ),
        "{error:?}"
    );

    let cyclic = Document::open(chain_pdf(3, true)).expect("opens");
    let page = cyclic.page(0).expect("page");
    let error = cyclic
        .link_actions_detail_on(&page)
        .expect_err("cyclic chain");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "a /GoToE action's /T chain is cyclic"
        ),
        "{error:?}"
    );

    let ok = Document::open(chain_pdf(64, false)).expect("opens");
    assert!(matches!(only_detail(&ok), ActionDetail::GoToE { .. }));
}

#[test]
fn open_action_detail_keeps_base_model_while_full_detail_reads_new_kinds() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /GoToE /F (x.pdf) /D 0 >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens");
    assert_eq!(
        document.open_action_detail().expect("base"),
        Some(Action::Other("other"))
    );
    assert_eq!(
        document.open_action_full_detail().expect("full"),
        Some(ActionDetail::GoToE {
            file: "x.pdf".into(),
            destination: RemoteDestination {
                page: Some(0),
                kind: DestinationKind::Unknown,
                name: None,
            },
            new_window: false,
            target: None,
        })
    );
}
