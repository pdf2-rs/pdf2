//! Outline `/C` title colour reading and authoring (§12.3.3, Table 154).

use pdf2::{
    Action, ActionDetail, ActionOutlineEntry, DestinationKind, DestinationView, Document,
    DocumentBuilder, Error, MutableDocument, OutlineDestination, Rect, StyledActionOutlineEntry,
};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn three_pages() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".to_owned(),
    ])
}

fn fit(page: usize) -> OutlineDestination {
    OutlineDestination {
        page,
        view: DestinationView::Fit,
    }
}

fn styled_entry(
    title: &str,
    destination: Option<OutlineDestination>,
    action: Option<ActionDetail>,
    colour: Option<[f64; 3]>,
    children: Vec<StyledActionOutlineEntry>,
) -> StyledActionOutlineEntry {
    StyledActionOutlineEntry {
        title: title.to_owned(),
        destination,
        action,
        open: false,
        bold: false,
        italic: false,
        colour,
        children,
    }
}

#[test]
fn styled_outlines_read_nested_colours_and_descendants() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Outlines /First 7 0 R /Last 9 0 R /Count 3 >>".to_owned(),
        "<< /Title (Top) /Parent 6 0 R /Next 8 0 R /First 10 0 R /Last 10 0 R /Count 2 /Dest [3 0 R /Fit] /C [1 0 0] >>".to_owned(),
        "<< /Title (Sibling) /Parent 6 0 R /Prev 7 0 R /Next 9 0 R /Dest [4 0 R /XYZ null null null] /C 17 0 R >>".to_owned(),
        "<< /Title (Third) /Parent 6 0 R /Prev 8 0 R /Dest [5 0 R /FitH 100] /C null >>".to_owned(),
        "<< /Title (Child) /Parent 7 0 R /First 11 0 R /Last 11 0 R /Count 1 /Dest [4 0 R /Fit] /C [0 0.5 1] >>".to_owned(),
        "<< /Title (Grandchild) /Parent 10 0 R /Dest [5 0 R /Fit] /C [0 0.25 0] >>".to_owned(),
        "[0 0 0]".to_owned(),
        "[0 0 0]".to_owned(),
        "[0 0 0]".to_owned(),
        "[0 0 0]".to_owned(),
        "[0 0 0]".to_owned(),
        "[0.2 0.4 0.6]".to_owned(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let styled = document.outlines_styled().expect("styled outlines");
    assert_eq!(styled.len(), 3);
    let top = &styled[0];
    assert_eq!(top.title, "Top");
    assert!(top.open && !top.bold && !top.italic);
    assert_eq!(top.colour, Some([1.0, 0.0, 0.0]));
    assert_eq!(
        top.destination.as_ref().map(|d| (d.page, d.kind)),
        Some((Some(0), DestinationKind::Fit))
    );
    assert_eq!(top.children.len(), 1);
    let child = &top.children[0];
    assert_eq!(child.title, "Child");
    assert!(child.open);
    assert_eq!(child.colour, Some([0.0, 0.5, 1.0]));
    assert_eq!(child.destination.as_ref().map(|d| d.page), Some(Some(1)));
    let grandchild = &child.children[0];
    assert_eq!(grandchild.title, "Grandchild");
    assert_eq!(grandchild.colour, Some([0.0, 0.25, 0.0]));
    assert_eq!(
        grandchild.destination.as_ref().map(|d| d.page),
        Some(Some(2))
    );
    let sibling = &styled[1];
    assert_eq!(sibling.title, "Sibling");
    assert_eq!(sibling.colour, Some([0.2, 0.4, 0.6]));
    assert_eq!(
        sibling.destination.as_ref().map(|d| d.kind),
        Some(DestinationKind::Xyz)
    );
    let third = &styled[2];
    assert_eq!(third.title, "Third");
    assert_eq!(third.colour, None);
    assert_eq!(
        third.destination.as_ref().map(|d| d.kind),
        Some(DestinationKind::FitHorizontally)
    );

    assert_eq!(
        document.outline_colours().expect("colours"),
        vec![
            Some([1.0, 0.0, 0.0]),
            Some([0.0, 0.5, 1.0]),
            Some([0.0, 0.25, 0.0]),
            Some([0.2, 0.4, 0.6]),
            None,
        ]
    );
    let legacy = document.outlines().expect("outlines");
    assert_eq!(legacy.len(), 3);
    assert_eq!(legacy[0].title, "Top");
    assert_eq!(legacy[0].children[0].children[0].title, "Grandchild");

    let empty = Document::open(three_pages()).expect("opens");
    assert!(empty.outlines_styled().expect("styled").is_empty());
    assert!(empty.outline_colours().expect("colours").is_empty());
}

#[test]
fn styled_outlines_refuse_malformed_colours() {
    for colour in [
        "[1 0]",
        "[1 0 0 0]",
        "(red)",
        "[/Red 0 0]",
        "[1 (x) 0]",
        "[1 0 null]",
        "[1 2 0]",
        "[-0.5 0 0]",
    ] {
        let bytes = pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
            "<< /Type /Outlines /First 5 0 R /Last 5 0 R /Count 1 >>".to_owned(),
            format!("<< /Title (Item) /Parent 4 0 R /C {colour} >>"),
        ]);
        let document = Document::open(&bytes[..]).expect("opens");
        assert!(
            matches!(document.outlines_styled(), Err(Error::Malformed { .. })),
            "colour {colour} should be refused"
        );
        assert!(
            matches!(document.outline_colours(), Err(Error::Malformed { .. })),
            "colour {colour} should be refused by outline_colours"
        );
        assert_eq!(
            document.outlines().expect("legacy outlines").len(),
            1,
            "the legacy reader ignores /C"
        );
    }
}

#[test]
fn outline_colour_authoring_round_trips_and_clears() {
    let bytes = three_pages();
    let mut entries = vec![styled_entry(
        "Red",
        Some(fit(0)),
        None,
        Some([1.0, 0.0, 0.0]),
        vec![
            styled_entry(
                "Blue",
                Some(fit(1)),
                None,
                Some([0.0, 0.5, 1.0]),
                Vec::new(),
            ),
            styled_entry(
                "Link",
                None,
                Some(ActionDetail::Action(Action::Uri(
                    "https://example.com".to_owned(),
                ))),
                Some([0.0, 1.0, 0.0]),
                Vec::new(),
            ),
        ],
    )];
    entries.push(styled_entry("Plain", Some(fit(2)), None, None, Vec::new()));
    entries[0].open = true;
    entries[0].bold = true;
    entries[0].children[1].italic = true;

    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    edit.set_outlines_styled(&entries)
        .expect("set styled outlines");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let styled = reopened.outlines_styled().expect("styled");
    assert_eq!(styled.len(), 2);
    assert_eq!(styled[0].title, "Red");
    assert!(styled[0].open && styled[0].bold && !styled[0].italic);
    assert_eq!(styled[0].colour, Some([1.0, 0.0, 0.0]));
    assert_eq!(
        styled[0].destination.as_ref().map(|d| d.page),
        Some(Some(0))
    );
    assert_eq!(styled[0].children.len(), 2);
    assert_eq!(styled[0].children[0].title, "Blue");
    assert_eq!(styled[0].children[0].colour, Some([0.0, 0.5, 1.0]));
    assert_eq!(
        styled[0].children[0].destination.as_ref().map(|d| d.page),
        Some(Some(1))
    );
    let link = &styled[0].children[1];
    assert_eq!(link.title, "Link");
    assert!(link.italic);
    assert_eq!(link.colour, Some([0.0, 1.0, 0.0]));
    assert_eq!(link.destination, None);
    assert_eq!(styled[1].title, "Plain");
    assert_eq!(styled[1].colour, None);
    assert_eq!(
        styled[1].destination.as_ref().map(|d| d.page),
        Some(Some(2))
    );
    assert_eq!(
        reopened.outline_colours().expect("colours"),
        vec![
            Some([1.0, 0.0, 0.0]),
            Some([0.0, 0.5, 1.0]),
            Some([0.0, 1.0, 0.0]),
            None,
        ]
    );
    let actions = reopened.outline_actions().expect("actions");
    assert!(actions[0].action.is_none());
    assert!(actions[0].children[0].action.is_none());
    assert_eq!(
        actions[0].children[1].action,
        Some(ActionDetail::Action(Action::Uri(
            "https://example.com".to_owned()
        )))
    );

    // Every authored item records its `/C` array; Plain has none.
    let outline_root = reopened
        .catalog_dict()
        .expect("catalog")
        .get(b"Outlines")
        .cloned()
        .expect("outlines");
    let pdf2::Object::Reference(root_id) = outline_root else {
        panic!("expected an indirect /Outlines root");
    };
    let root = reopened
        .get_object(root_id)
        .expect("root")
        .as_dict()
        .cloned()
        .expect("root dictionary");
    let pdf2::Object::Reference(first_id) = root.get(b"First").cloned().expect("first") else {
        panic!("expected a first reference");
    };
    let first = reopened
        .get_object(first_id)
        .expect("first")
        .as_dict()
        .cloned()
        .expect("first dictionary");
    assert_eq!(
        first.get(b"C"),
        Some(&pdf2::Object::Array(vec![
            pdf2::Object::Real(1.0),
            pdf2::Object::Real(0.0),
            pdf2::Object::Real(0.0),
        ]))
    );

    // Clearing one colour and changing another leaves titles, actions,
    // destinations and children intact.
    let mut updated = entries.clone();
    updated[0].colour = None;
    updated[0].children[1].colour = None;
    updated[1].colour = Some([0.25, 0.25, 0.25]);
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_outlines_styled(&updated).expect("update colours");
    let saved = edit.save_incremental().expect("save update");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.outline_colours().expect("colours"),
        vec![None, Some([0.0, 0.5, 1.0]), None, Some([0.25, 0.25, 0.25])]
    );
    let styled = reopened.outlines_styled().expect("styled");
    assert_eq!(styled[0].title, "Red");
    assert!(styled[0].open && styled[0].bold);
    assert_eq!(styled[0].children[1].title, "Link");
    assert!(styled[0].children[1].italic);
    assert_eq!(styled[1].title, "Plain");
    let actions = reopened.outline_actions().expect("actions");
    assert_eq!(
        actions[0].children[1].action,
        Some(ActionDetail::Action(Action::Uri(
            "https://example.com".to_owned()
        )))
    );

    // A subsequent replacement with all colours absent clears every `/C`.
    let mut cleared = entries.clone();
    for entry in &mut cleared {
        entry.colour = None;
        for child in &mut entry.children {
            child.colour = None;
        }
    }
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_outlines_styled(&cleared).expect("clear colours");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        reopened.outline_colours().expect("colours"),
        vec![None, None, None, None]
    );
    let styled = reopened.outlines_styled().expect("styled");
    assert_eq!(styled[0].title, "Red");
    assert_eq!(styled[0].children[0].title, "Blue");
    assert_eq!(styled[0].children[1].title, "Link");
    assert_eq!(styled[1].title, "Plain");
    assert!(styled.iter().all(|entry| entry.colour.is_none()));
    assert!(
        styled
            .iter()
            .all(|entry| entry.children.iter().all(|child| child.colour.is_none()))
    );
}

#[test]
fn outline_colour_authoring_refuses_invalid_atomically() {
    let base = three_pages();
    let mut edit = MutableDocument::new(Document::open(&base[..]).expect("opens"));
    let valid = [styled_entry(
        "Keep",
        Some(fit(0)),
        None,
        Some([0.1, 0.2, 0.3]),
        Vec::new(),
    )];
    edit.set_outlines_styled(&valid).expect("set valid");
    let saved = edit.save_incremental().expect("save");

    for colour in [
        [1.1, 0.0, 0.0],
        [-0.1, 0.0, 0.0],
        [f64::NAN, 0.0, 0.0],
        [0.0, f64::INFINITY, 0.0],
        [0.0, 0.0, f64::NEG_INFINITY],
    ] {
        let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
        let bad = [styled_entry(
            "Bad",
            Some(fit(0)),
            None,
            Some(colour),
            Vec::new(),
        )];
        assert!(
            edit.set_outlines_styled(&bad).is_err(),
            "colour {colour:?} should be refused"
        );
        assert!(
            edit.changes().is_empty(),
            "refused colour {colour:?} leaves no overlay writes"
        );
    }

    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.outline_colours().expect("colours"),
        vec![Some([0.1, 0.2, 0.3])]
    );

    let mut builder = DocumentBuilder::new();
    for _ in 0..2 {
        builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    }
    builder
        .set_outlines_styled(&valid)
        .expect("builder set valid");
    for colour in [[1.1, 0.0, 0.0], [-0.1, 0.0, 0.0], [f64::NAN, 0.0, 0.0]] {
        let bad = [styled_entry(
            "Bad",
            Some(fit(0)),
            None,
            Some(colour),
            Vec::new(),
        )];
        assert!(
            builder.set_outlines_styled(&bad).is_err(),
            "builder should refuse colour {colour:?}"
        );
    }
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let styled = reopened.outlines_styled().expect("styled");
    assert_eq!(styled.len(), 1);
    assert_eq!(styled[0].title, "Keep");
    assert_eq!(styled[0].colour, Some([0.1, 0.2, 0.3]));

    let built = [styled_entry(
        "Top",
        Some(fit(0)),
        None,
        Some([1.0, 0.0, 1.0]),
        vec![styled_entry(
            "Child",
            None,
            Some(ActionDetail::Action(Action::Named("NextPage".to_owned()))),
            Some([0.0, 0.5, 1.0]),
            Vec::new(),
        )],
    )];
    builder.set_outlines_styled(&built).expect("builder styled");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let styled = reopened.outlines_styled().expect("styled");
    assert_eq!(styled.len(), 1);
    assert_eq!(styled[0].title, "Top");
    assert_eq!(styled[0].colour, Some([1.0, 0.0, 1.0]));
    assert_eq!(styled[0].children.len(), 1);
    assert_eq!(styled[0].children[0].title, "Child");
    assert_eq!(styled[0].children[0].colour, Some([0.0, 0.5, 1.0]));
    assert_eq!(
        reopened.outline_actions().expect("actions")[0].children[0].action,
        Some(ActionDetail::Action(Action::Named("NextPage".to_owned())))
    );

    // The existing action entry type is unchanged and ignores colours.
    let action_entry = ActionOutlineEntry {
        title: "Legacy".to_owned(),
        destination: None,
        action: Some(ActionDetail::Action(Action::Named("NextPage".to_owned()))),
        open: false,
        bold: false,
        italic: false,
        children: Vec::new(),
    };
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_outlines_with_actions(&[action_entry])
        .expect("legacy set");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(reopened.outline_colours().expect("colours"), vec![None]);
    assert_eq!(
        reopened.outline_actions().expect("actions")[0].action,
        Some(ActionDetail::Action(Action::Named("NextPage".to_owned())))
    );
}
