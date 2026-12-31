//! Stamp annotation `/Contents` type handling (§12.5.6.12).

use pdf2::{Document, Error, StampAnnotation};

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

fn annotated(annotation: &str) -> Document {
    Document::open(
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
            annotation,
        ])[..],
    )
    .expect("opens")
}

#[test]
fn stamp_contents_null_absent_and_string_read_distinctly() {
    let stamps =
        annotated("<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Contents (Approved) >>")
            .stamp_annotations(0)
            .expect("stamps read");
    assert_eq!(
        stamps,
        vec![StampAnnotation {
            id: Some(pdf2::ObjectId::new(4, 0)),
            rect: pdf2::Rect::new(0.0, 0.0, 10.0, 10.0),
            name: None,
            intent: None,
            contents: Some(String::from("Approved")),
        }]
    );

    for annotation in [
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Contents null >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Name /Approved >>",
    ] {
        let stamps = annotated(annotation)
            .stamp_annotations(0)
            .expect("stamps read");
        assert_eq!(stamps.len(), 1, "{annotation}");
        assert_eq!(stamps[0].contents, None, "{annotation}");
    }
}

#[test]
fn stamp_contents_refuses_present_non_strings() {
    for annotation in [
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Contents 7 >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Contents [1 2] >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Contents /Approved >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] /Contents true >>",
    ] {
        let result = annotated(annotation).stamp_annotations(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{annotation}: {result:?}"
        );
    }
}
