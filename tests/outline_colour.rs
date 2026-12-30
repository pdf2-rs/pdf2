fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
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

fn one_page_document() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>",
    ])
}

fn has_colour_entry(bytes: &[u8]) -> bool {
    bytes.windows(2).enumerate().any(|(index, window)| {
        window == b"/C"
            && bytes
                .get(index + 2)
                .is_none_or(|byte| !byte.is_ascii_alphanumeric())
    })
}

#[test]
fn styled_outlines_read_nested_colours_without_changing_outlines() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R /Last 4 0 R /Count 2 >>",
        "<< /Title (Chapter) /Parent 3 0 R /C [1 0.5 0] /First 5 0 R >>",
        "<< /Title (Plain) /Parent 4 0 R /C [0 0.25 1] >>",
    ]))
    .expect("opens");
    let styled = document.styled_outlines().expect("styled outlines");
    assert_eq!(styled.len(), 1);
    assert_eq!(styled[0].title, "Chapter");
    assert_eq!(styled[0].colour, Some([1.0, 0.5, 0.0]));
    assert_eq!(styled[0].children.len(), 1);
    assert_eq!(styled[0].children[0].title, "Plain");
    assert_eq!(styled[0].children[0].colour, Some([0.0, 0.25, 1.0]));
    let plain = document.outlines().expect("outlines");
    assert_eq!(plain.len(), 1);
    assert_eq!(plain[0].children.len(), 1);
    assert_eq!(plain[0].title, "Chapter");
}

#[test]
fn styled_outlines_refuse_malformed_colours_while_outlines_still_reads() {
    let cases = [
        "<< /Title (Bad) /Parent 3 0 R /C (red) >>",
        "<< /Title (Bad) /Parent 3 0 R /C [1 0 0 0] >>",
        "<< /Title (Bad) /Parent 3 0 R /C [1.5 0 0] >>",
        "<< /Title (Bad) /Parent 3 0 R /C [0 -0.1 0] >>",
        "<< /Title (Bad) /Parent 3 0 R /C [0 (x) 0] >>",
        "<< /Title (Bad) /Parent 3 0 R /C [0 0] >>",
    ];
    for item in cases {
        let document = pdf2::Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /Outlines /First 4 0 R /Last 4 0 R /Count 1 >>",
            item,
        ]))
        .expect("opens");
        assert!(
            document.styled_outlines().is_err(),
            "expected refusal for {item}"
        );
        assert_eq!(document.outlines().expect("outlines").len(), 1);
    }
}

#[test]
fn styled_outlines_refuse_non_finite_colour() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R /Last 4 0 R /Count 1 >>",
        "<< /Title (Bad) /Parent 3 0 R /C [1e999 0 0] >>",
    ]))
    .expect("opens");
    assert!(document.styled_outlines().is_err());
}

#[test]
fn styled_authoring_round_trips_colour_and_next_chain() {
    use pdf2::{
        Action, ActionDetail, ActionStep, DestinationView, MutableDocument, OutlineDestination,
        StyledOutlineEntry,
    };
    let mut edit =
        MutableDocument::new(pdf2::Document::open(one_page_document()).expect("base document"));
    edit.set_outlines_styled(&[StyledOutlineEntry {
        title: "Chapter".to_owned(),
        destination: Some(OutlineDestination {
            page: 0,
            view: DestinationView::Fit,
        }),
        action: None,
        open: true,
        bold: true,
        italic: false,
        colour: Some([0.25, 0.5, 0.75]),
        children: vec![StyledOutlineEntry {
            title: "Section".to_owned(),
            destination: None,
            action: Some(ActionStep {
                action: ActionDetail::Action(Action::Uri("https://example.com".to_owned())),
                next: vec![ActionStep {
                    action: ActionDetail::Action(Action::Named("NextPage".to_owned())),
                    next: Vec::new(),
                }],
            }),
            open: false,
            bold: false,
            italic: false,
            colour: None,
            children: Vec::new(),
        }],
    }])
    .expect("writes outlines");
    let saved = edit.save_incremental().expect("saves");
    assert!(has_colour_entry(&saved));
    let document = pdf2::Document::open(saved.as_slice()).expect("reopens");
    let styled = document.styled_outlines().expect("styled outlines");
    assert_eq!(styled[0].colour, Some([0.25, 0.5, 0.75]));
    assert_eq!(styled[0].children[0].colour, None);
    let actions = document
        .outline_actions_with_next()
        .expect("actions with next");
    let step = actions[0].children[0]
        .action
        .as_ref()
        .expect("child action");
    assert_eq!(step.next.len(), 1);
    assert_eq!(
        step.next[0].action,
        ActionDetail::Action(Action::Named("NextPage".to_owned()))
    );
}

#[test]
fn styled_authoring_omits_absent_colour_and_refuses_atomically() {
    use pdf2::{DestinationView, MutableDocument, OutlineDestination, StyledOutlineEntry};
    let mut edit =
        MutableDocument::new(pdf2::Document::open(one_page_document()).expect("base document"));
    let entry = |title: &str, colour: Option<[f64; 3]>| StyledOutlineEntry {
        title: title.to_owned(),
        destination: Some(OutlineDestination {
            page: 0,
            view: DestinationView::Fit,
        }),
        action: None,
        open: false,
        bold: false,
        italic: false,
        colour,
        children: Vec::new(),
    };
    edit.set_outlines_styled(&[entry("Plain", None)])
        .expect("writes plain outline");
    let saved = edit.save_incremental().expect("saves");
    assert!(!has_colour_entry(&saved));
    assert_eq!(
        pdf2::Document::open(saved.as_slice())
            .expect("reopens")
            .styled_outlines()
            .expect("styled")[0]
            .colour,
        None
    );

    let mut edit =
        MutableDocument::new(pdf2::Document::open(one_page_document()).expect("base document"));
    edit.set_outlines_styled(&[entry("Before", Some([0.0, 0.0, 1.0]))])
        .expect("writes starting outline");
    let error = edit
        .set_outlines_styled(&[
            entry("Valid", Some([0.0, 1.0, 0.0])),
            entry("Invalid", Some([2.0, 0.0, 0.0])),
        ])
        .expect_err("refuses out-of-range colour");
    assert!(error.to_string().contains("outline colour"), "{error}");
    for colour in [
        [f64::NAN, 0.0, 0.0],
        [f64::INFINITY, 0.0, 0.0],
        [-0.01, 0.0, 0.0],
    ] {
        assert!(
            edit.set_outlines_styled(&[entry("Bad", Some(colour))])
                .is_err(),
            "refuses {colour:?}"
        );
    }
    let saved = edit.save_incremental().expect("saves");
    let document = pdf2::Document::open(saved.as_slice()).expect("reopens");
    let styled = document.styled_outlines().expect("styled");
    assert_eq!(styled.len(), 1);
    assert_eq!(styled[0].title, "Before");
    assert_eq!(styled[0].colour, Some([0.0, 0.0, 1.0]));
}
