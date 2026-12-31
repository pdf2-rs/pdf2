//! Annotation `/AA` `/Fo` and `/Bl` triggers apply to widget annotations only
//! (Table 166).

use pdf2::{Action, AnnotationAdditionalActions, Document, Error};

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

fn with_annotation(annotation: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        annotation,
        "<< /S /URI /URI (https://example.com/focus) >>",
        "<< /S /URI /URI (https://example.com/blur) >>",
    ]))
    .expect("opens")
}

fn focus_action() -> pdf2::ActionDetail {
    Action::Uri("https://example.com/focus".into()).into()
}

fn blur_action() -> pdf2::ActionDetail {
    Action::Uri("https://example.com/blur".into()).into()
}

#[test]
fn widget_reads_focus_and_blur_triggers() {
    let document = with_annotation(
        "<< /Type /Annot /Subtype /Widget /Rect [0 0 50 20] \
         /AA << /Fo 5 0 R /Bl 6 0 R >> >>",
    );
    let actions = document
        .page_annotation_additional_actions(0)
        .expect("widget triggers read");
    assert_eq!(
        actions,
        vec![Some(AnnotationAdditionalActions {
            focus: Some(focus_action()),
            blur: Some(blur_action()),
            ..AnnotationAdditionalActions::default()
        })]
    );
}

#[test]
fn non_widget_rejects_focus_and_blur_triggers() {
    for (subtype, trigger, object) in [
        ("Highlight", "Fo", "5 0 R"),
        ("Highlight", "Bl", "6 0 R"),
        (
            "Square",
            "Fo",
            "<< /S /URI /URI (https://example.com/focus) >>",
        ),
    ] {
        let annotation = format!(
            "<< /Type /Annot /Subtype /{subtype} /Rect [0 0 50 20] \
             /AA << /{trigger} {object} >> >>"
        );
        let document = with_annotation(&annotation);
        match document.page_annotation_additional_actions(0) {
            Err(Error::Malformed { what, .. }) => assert_eq!(
                what,
                "annotation /Fo and /Bl triggers apply only to widget annotations"
            ),
            other => panic!("{subtype} /{trigger}: unexpected result {other:?}"),
        }
    }
}

#[test]
fn non_widget_pointer_triggers_still_read() {
    let document = with_annotation(
        "<< /Type /Annot /Subtype /Text /Rect [0 0 50 20] \
         /AA << /E 5 0 R /X 6 0 R >> >>",
    );
    assert_eq!(
        document
            .page_annotation_additional_actions(0)
            .expect("pointer triggers read"),
        vec![Some(AnnotationAdditionalActions {
            enter: Some(focus_action()),
            exit: Some(blur_action()),
            ..AnnotationAdditionalActions::default()
        })]
    );
}

#[test]
fn non_widget_null_focus_and_blur_are_absent() {
    let document = with_annotation(
        "<< /Type /Annot /Subtype /Highlight /Rect [0 0 50 20] \
         /AA << /Fo null /Bl null >> >>",
    );
    assert_eq!(
        document
            .page_annotation_additional_actions(0)
            .expect("null triggers read as absent"),
        vec![Some(AnnotationAdditionalActions::default())]
    );
}
