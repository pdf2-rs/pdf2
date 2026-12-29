use pdf2::{
    Action, AnnotationAdditionalActions, AnnotationReviewState, Destination, DestinationKind,
    Document, LineEndings, MutableDocument, ObjectId,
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

fn annotation_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 8 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] >>",
        "<< /Type /Annot /Subtype /Popup /Rect [60 10 160 80] >>",
        "<< /Type /Annot /Subtype /Line /Rect [10 50 80 80] /L [10 50 80 80] >>",
        "<< /OCGs [9 0 R 10 0 R] /D << /BaseState /OFF /ON [9 0 R] >> >>",
        "<< /Type /Annot /Subtype /Text /Rect [120 50 140 70] >>",
        "<< /Type /OCG /Name (Layer A) >>",
        "<< /Type /OCG /Name (Layer B) >>",
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn review_state_and_highlight_mode_round_trip_and_refuse() {
    let base = annotation_pdf();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_review_states(0).expect("states"),
        vec![None, None, None, None]
    );
    assert_eq!(
        doc.page_annotation_highlight_modes(0).expect("modes"),
        vec![None, None, None, None]
    );

    let review = AnnotationReviewState {
        model: "Review".into(),
        state: "Accepted".into(),
    };
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_review_state(0, 3, Some(&review))
        .expect("sets state");
    edit.set_page_annotation_highlight_mode(0, 3, Some("O"))
        .expect("sets mode");
    let doc = reopened(edit);
    let states = doc.page_annotation_review_states(0).expect("states");
    assert_eq!(states[3], Some(review.clone()));
    assert_eq!(states[0], None);
    let modes = doc.page_annotation_highlight_modes(0).expect("modes");
    assert_eq!(modes[3].as_deref(), Some("O"));
    assert_eq!(modes[0], None);

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_review_state(0, 3, Some(&review))
        .expect("sets");
    edit.set_page_annotation_review_state(0, 3, None)
        .expect("clears");
    edit.set_page_annotation_highlight_mode(0, 3, Some("P"))
        .expect("sets");
    edit.set_page_annotation_highlight_mode(0, 3, None)
        .expect("clears");
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_review_states(0).expect("states")[3],
        None
    );
    assert_eq!(
        doc.page_annotation_highlight_modes(0).expect("modes")[3],
        None
    );

    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_review_state(
            0,
            3,
            Some(&AnnotationReviewState {
                model: "Review".into(),
                state: "Marked".into(),
            }),
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_review_state(
            0,
            3,
            Some(&AnnotationReviewState {
                model: "Custom".into(),
                state: "Accepted".into(),
            }),
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_highlight_mode(0, 3, Some("X"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_highlight_mode(0, 9, Some("N"))
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn line_endings_round_trip_clear_and_refuse() {
    let base = annotation_pdf();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_line_endings(0).expect("ends"),
        vec![None, None, None, None]
    );
    let endings = LineEndings {
        start: "ClosedArrow".into(),
        end: "Circle".into(),
    };
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_line_endings(0, 2, Some(&endings))
        .expect("sets");
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_line_endings(0).expect("ends")[2],
        Some(endings.clone())
    );
    assert_eq!(doc.page_annotation_line_endings(0).expect("ends")[0], None);

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_line_endings(0, 2, Some(&endings))
        .expect("sets");
    edit.set_page_annotation_line_endings(0, 2, None)
        .expect("clears");
    let doc = reopened(edit);
    assert_eq!(doc.page_annotation_line_endings(0).expect("ends")[2], None);

    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_line_endings(
            0,
            2,
            Some(&LineEndings {
                start: "Arrow".into(),
                end: "None".into(),
            }),
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_line_endings(
            0,
            9,
            Some(&LineEndings {
                start: "None".into(),
                end: "None".into(),
            }),
        )
        .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn popup_links_set_round_trip_clear_and_refuse() {
    let base = annotation_pdf();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_popups(0).expect("popups"),
        vec![None, None, None, None]
    );
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_popup(0, 0, 1).expect("links");
    let doc = reopened(edit);
    let links = doc.page_annotation_popups(0).expect("popups");
    let parent = links[0].as_ref().expect("parent link");
    assert_eq!(parent.popup, Some(ObjectId::new(5, 0)));
    assert_eq!(parent.popup_index, Some(1));
    assert_eq!(parent.parent, None);
    let popup = links[1].as_ref().expect("popup link");
    assert_eq!(popup.parent, Some(ObjectId::new(4, 0)));
    assert_eq!(popup.parent_index, Some(0));
    assert_eq!(popup.popup, None);

    // A parent cannot link a second popup until the first is cleared.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_popup(0, 0, 1).expect("links");
    assert!(edit.set_page_annotation_popup(0, 0, 1).is_ok());
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_popup(0, 0, 1).expect("links");
    let before_link = edit.save_incremental().expect("saves");
    assert!(edit.set_page_annotation_popup(0, 0, 2).is_err());
    assert!(edit.set_page_annotation_popup(0, 0, 0).is_err());
    assert!(edit.set_page_annotation_popup(0, 3, 2).is_err());
    assert_eq!(edit.save_incremental().expect("saves"), before_link);

    // Clearing the parent side removes the popup's reciprocal /Parent.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_popup(0, 0, 1).expect("links");
    edit.clear_page_annotation_popup(0, 0).expect("clears");
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_popups(0).expect("popups"),
        vec![None, None, None, None]
    );

    // Clearing the popup side removes the parent's /Popup too.
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.set_page_annotation_popup(0, 0, 1).expect("links");
    edit.clear_page_annotation_popup(0, 1).expect("clears");
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_popups(0).expect("popups"),
        vec![None, None, None, None]
    );
}

#[test]
fn optional_content_assignment_round_trips_clears_and_refuses() {
    let base = annotation_pdf();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_optional_content(0).expect("oc"),
        vec![None, None, None, None]
    );
    let group = ObjectId::new(9, 0);
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_optional_content(0, 0, Some(group))
        .expect("assigns");
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_optional_content(0).expect("oc")[0],
        Some(group)
    );
    assert_eq!(
        doc.page_annotation_optional_content(0).expect("oc")[1],
        None
    );

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_optional_content(0, 0, Some(ObjectId::new(10, 0)))
        .expect("assigns");
    edit.set_page_annotation_optional_content(0, 0, None)
        .expect("clears");
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_optional_content(0).expect("oc")[0],
        None
    );

    // An undeclared group and the wrong page are refused atomically.
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_optional_content(0, 0, Some(ObjectId::new(99, 0)))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_optional_content(0, 9, Some(group))
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn malformed_annotation_properties_are_refused_on_read() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [0 0 10 10] /State /Accepted >>",
        "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /LE [/None] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /OC << /Type /OCMD >> >>",
    ]);
    let doc = Document::open(base).expect("opens");
    assert!(doc.page_annotation_review_states(0).is_err());
    assert!(doc.page_annotation_line_endings(0).is_err());
    assert!(doc.page_annotation_optional_content(0).is_err());
}

fn additional_actions_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /Contents (keep) >>",
        "<< /Type /Annot /Subtype /Widget /Rect [60 10 160 30] /T (Field) /FT /Tx >>",
    ])
}

fn annotation_actions() -> AnnotationAdditionalActions {
    AnnotationAdditionalActions {
        enter: Some(Action::Uri("https://example.com/enter".into()).into()),
        exit: Some(
            Action::GoTo(Destination {
                page: Some(0),
                page_ref: Some(ObjectId::new(3, 0)),
                kind: DestinationKind::Fit,
            })
            .into(),
        ),
        mouse_down: Some(
            Action::Hide {
                fields: vec!["Field".into()],
                hidden: false,
            }
            .into(),
        ),
        mouse_up: Some(Action::Named("NextPage".into()).into()),
        focus: Some(Action::Uri("https://example.com/focus".into()).into()),
        blur: Some(
            Action::Hide {
                fields: vec!["Field".into()],
                hidden: true,
            }
            .into(),
        ),
    }
}

#[test]
fn annotation_additional_actions_round_trip_clear_and_refuse() {
    let base = additional_actions_pdf();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![None, None]
    );

    let general = AnnotationAdditionalActions {
        focus: None,
        blur: None,
        ..annotation_actions()
    };
    let widget = annotation_actions();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_additional_actions(0, 0, &general)
        .expect("sets general");
    edit.set_page_annotation_additional_actions(0, 1, &widget)
        .expect("sets widget");
    let doc = reopened(edit);
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![Some(general.clone()), Some(widget.clone())]
    );
    // Unrelated keys stay intact on both annotations.
    let details = doc.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
    assert_eq!(details[1].subtype, "Widget");

    // Clearing one annotation leaves the other /AA in place.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_additional_actions(0, 0, &general)
        .expect("sets");
    edit.set_page_annotation_additional_actions(0, 1, &widget)
        .expect("sets");
    edit.clear_page_annotation_additional_actions(0, 1)
        .expect("clears");
    assert_eq!(
        reopened(edit)
            .page_annotation_additional_actions(0)
            .expect("reads"),
        vec![Some(general.clone()), None]
    );

    // An all-None struct removes /AA as well.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_additional_actions(0, 0, &general)
        .expect("sets");
    edit.set_page_annotation_additional_actions(0, 0, &AnnotationAdditionalActions::default())
        .expect("removes");
    assert_eq!(
        reopened(edit)
            .page_annotation_additional_actions(0)
            .expect("reads"),
        vec![None, None]
    );

    // Refusals happen before anything changes.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    let focus_only = AnnotationAdditionalActions {
        focus: Some(Action::Uri("https://example.com".into()).into()),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 0, &focus_only)
            .is_err()
    );
    let bad_destination = AnnotationAdditionalActions {
        enter: Some(
            Action::GoTo(Destination {
                page: Some(9),
                page_ref: None,
                kind: DestinationKind::Fit,
            })
            .into(),
        ),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &bad_destination)
            .is_err()
    );
    let unsupported = AnnotationAdditionalActions {
        enter: Some(Action::Other("javascript").into()),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &unsupported)
            .is_err()
    );
    let oversized_action = AnnotationAdditionalActions {
        enter: Some(
            Action::Hide {
                fields: vec![String::from("Field"); 4097],
                hidden: true,
            }
            .into(),
        ),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &oversized_action)
            .is_err()
    );
    let oversized_text = AnnotationAdditionalActions {
        enter: Some(Action::Uri("x".repeat(4097)).into()),
        ..AnnotationAdditionalActions::default()
    };
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &oversized_text)
            .is_err()
    );
    assert!(
        edit.set_page_annotation_additional_actions(0, 9, &general)
            .is_err()
    );
    assert!(
        edit.set_page_annotation_additional_actions(9, 0, &general)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn annotation_additional_actions_refuse_non_annotation_targets() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "(not-an-annotation)",
    ]);
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let actions = AnnotationAdditionalActions::default();
    assert!(
        edit.set_page_annotation_additional_actions(0, 1, &actions)
            .is_err()
    );
    assert!(edit.clear_page_annotation_additional_actions(0, 1).is_err());
    assert!(
        edit.set_page_annotation_additional_actions(0, 2, &actions)
            .is_err()
    );
    assert!(edit.clear_page_annotation_additional_actions(0, 2).is_err());
}
