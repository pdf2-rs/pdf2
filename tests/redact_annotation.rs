use pdf2::{Document, MutableDocument, Object, Rect, RedactProperties};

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

fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

fn target_pdf() -> Vec<u8> {
    let content = stream("0 1 0 rg 0 0 100 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &content,
    ])
}

fn handcrafted_redact_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /Contents (keep) \
         /OverlayText (Old) /DA (/Helv 12 Tf 0 g) /Q 1 /IC [0.2 0.3 0.4] /Repeat true >>",
        "<< /Type /Annot /Subtype /Square /Rect [70 10 90 30] >>",
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn redact_annotations_read_and_update_round_trip() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.add_redact_annotation(
        0,
        Rect::new(10.0, 60.0, 80.0, 80.0),
        [0.0, 0.2, 0.4],
        Some("REDACTED"),
    )
    .expect("redact");
    let document = reopened(edit);
    let items = document.redact_annotations(0).expect("redacts");
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert!(item.id.is_some());
    assert_eq!(item.rect, Rect::new(10.0, 60.0, 80.0, 80.0));
    assert_eq!(item.overlay_text.as_deref(), Some("REDACTED"));
    assert!(
        item.default_appearance
            .as_deref()
            .is_some_and(|da| da.contains("/Helv 12 Tf"))
    );
    assert_eq!(item.quadding, 0);
    assert_eq!(item.fill_color, vec![0.0, 0.2, 0.4]);
    assert_eq!(item.repeat, None);

    let updated = RedactProperties {
        overlay_text: Some(String::from("Updated")),
        default_appearance: Some(String::from("/Helv 14 Tf 0 0 1 rg")),
        quadding: Some(2),
        fill_color: vec![1.0, 1.0, 1.0],
        repeat: Some(true),
    };
    let mut edit = MutableDocument::new(document);
    edit.set_redact_annotation(0, 0, &updated)
        .expect("updates redact");
    let document = reopened(edit);
    let item = &document.redact_annotations(0).expect("redacts")[0];
    assert_eq!(item.rect, Rect::new(10.0, 60.0, 80.0, 80.0));
    assert_eq!(item.overlay_text.as_deref(), Some("Updated"));
    assert_eq!(
        item.default_appearance.as_deref(),
        Some("/Helv 14 Tf 0 0 1 rg")
    );
    assert_eq!(item.quadding, 2);
    assert_eq!(item.fill_color, vec![1.0, 1.0, 1.0]);
    assert_eq!(item.repeat, Some(true));
    let id = item.id.expect("indirect");
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("redact dictionary");
    };
    assert!(dict.get(b"AP").is_some(), "appearance preserved");

    let mut edit = MutableDocument::new(Document::open(handcrafted_redact_pdf()).expect("opens"));
    edit.set_redact_annotation(0, 0, &updated)
        .expect("updates handcrafted");
    let document = reopened(edit);
    let id = document.redact_annotations(0).expect("redacts")[0]
        .id
        .expect("indirect");
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("redact dictionary");
    };
    let Object::String(contents) = dict.get(b"Contents").expect("contents") else {
        panic!("contents string");
    };
    assert_eq!(contents.text_value(), "keep");
    let item = &document.redact_annotations(0).expect("redacts")[0];
    assert_eq!(item.overlay_text.as_deref(), Some("Updated"));
    assert_eq!(item.quadding, 2);
    assert_eq!(item.fill_color, vec![1.0, 1.0, 1.0]);
    assert_eq!(item.repeat, Some(true));

    let mut edit = MutableDocument::new(document);
    edit.set_redact_annotation(0, 0, &RedactProperties::default())
        .expect("clears redact");
    let document = reopened(edit);
    let item = &document.redact_annotations(0).expect("redacts")[0];
    assert_eq!(item.overlay_text, None);
    assert_eq!(item.default_appearance, None);
    assert_eq!(item.quadding, 0);
    assert!(item.fill_color.is_empty());
    assert_eq!(item.repeat, None);
    let id = item.id.expect("indirect");
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("redact dictionary");
    };
    assert!(dict.get(b"OverlayText").is_none());
    assert!(dict.get(b"DA").is_none());
    assert!(dict.get(b"Q").is_none());
    assert!(dict.get(b"IC").is_none());
    assert!(dict.get(b"Repeat").is_none());
    assert!(dict.get(b"Contents").is_some(), "unrelated key preserved");
    assert!(dict.get(b"Rect").is_some(), "rectangle preserved");
}

#[test]
fn redact_annotation_refuses_bad_values_and_targets_atomically() {
    let mut edit = MutableDocument::new(Document::open(handcrafted_redact_pdf()).expect("opens"));
    let valid = RedactProperties {
        overlay_text: Some(String::from("Overlay")),
        default_appearance: Some(String::from("/Helv 12 Tf 0 g")),
        quadding: Some(1),
        fill_color: vec![0.0, 0.0, 0.0],
        repeat: Some(false),
    };
    let oversized = "x".repeat(4097);
    let bad = [
        RedactProperties {
            quadding: Some(3),
            ..valid.clone()
        },
        RedactProperties {
            quadding: Some(-1),
            ..valid.clone()
        },
        RedactProperties {
            fill_color: vec![0.0, 0.0],
            ..valid.clone()
        },
        RedactProperties {
            fill_color: vec![f64::NAN, 0.0, 0.0],
            ..valid.clone()
        },
        RedactProperties {
            fill_color: vec![1.5, 0.0, 0.0],
            ..valid.clone()
        },
        RedactProperties {
            overlay_text: Some(String::new()),
            ..valid.clone()
        },
        RedactProperties {
            overlay_text: Some(oversized.clone()),
            ..valid.clone()
        },
        RedactProperties {
            default_appearance: Some(oversized),
            ..valid.clone()
        },
        valid.clone(),
    ];
    for (index, properties) in bad.iter().enumerate() {
        let result = if index == bad.len() - 1 {
            // The last case targets the page's Square annotation.
            edit.set_redact_annotation(0, 1, properties)
        } else {
            edit.set_redact_annotation(0, 0, properties)
        };
        assert!(result.is_err(), "case {index} should be refused");
        assert!(edit.changes().is_empty(), "case {index} left changes");
    }
    assert!(edit.set_redact_annotation(0, 2, &valid).is_err());
    assert!(edit.changes().is_empty());
    edit.set_redact_annotation(0, 0, &valid)
        .expect("valid update");
    assert!(!edit.changes().is_empty());
}

#[test]
fn redact_annotation_read_skips_other_subtypes_and_refuses_malformed() {
    let document = Document::open(handcrafted_redact_pdf()).expect("opens");
    let items = document.redact_annotations(0).expect("redacts");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].overlay_text.as_deref(), Some("Old"));
    assert_eq!(
        items[0].default_appearance.as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
    assert_eq!(items[0].quadding, 1);
    assert_eq!(items[0].fill_color, vec![0.2, 0.3, 0.4]);
    assert_eq!(items[0].repeat, Some(true));

    let malformed = |body: &str| {
        pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
            body,
        ])
    };
    let bad_quadding = Document::open(malformed(
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /Q 3 >>",
    ))
    .expect("opens");
    assert!(bad_quadding.redact_annotations(0).is_err());
    let bad_repeat = Document::open(malformed(
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /Repeat 1 >>",
    ))
    .expect("opens");
    assert!(bad_repeat.redact_annotations(0).is_err());
    let bad_color = Document::open(malformed(
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /IC [0 /Bad] >>",
    ))
    .expect("opens");
    assert!(bad_color.redact_annotations(0).is_err());
    let non_string_text = Document::open(malformed(
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /OverlayText 7 >>",
    ))
    .expect("opens");
    let items = non_string_text
        .redact_annotations(0)
        .expect("non-string text ignored");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].overlay_text, None);
}
