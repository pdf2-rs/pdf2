//! Read-side validation of `/PrinterMark` annotation `/MN` names.

use pdf2::{Document, Error};

fn annotated(annotation: &str) -> Document {
    let mut out = b"%PDF-2.0\n".to_vec();
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".to_string(),
        annotation.to_string(),
    ];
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
    Document::open(&out[..]).expect("opens")
}

fn assert_malformed(annotation: &str) {
    let document = annotated(annotation);
    let result = document.printer_mark_annotations(0);
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "{annotation}: {result:?}"
    );
}

#[test]
fn printer_mark_annotations_refuse_empty_names() {
    assert_malformed("<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN () >>");
    assert_malformed("<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN / >>");
}

#[test]
fn printer_mark_annotations_refuse_names_over_64_bytes() {
    let name = "x".repeat(65);
    assert_malformed(&format!(
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN /{name} >>"
    ));
    assert_malformed(&format!(
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN ({name}) >>"
    ));
}

#[test]
fn printer_mark_annotations_refuse_control_characters() {
    assert_malformed("<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN /A#01B >>");
    assert_malformed("<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN <410942> >>");
}

#[test]
fn printer_mark_annotations_accept_valid_names_and_normal_annotations_read() {
    let document =
        annotated("<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN /CropMarks >>");
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].name.as_deref(), Some("CropMarks"));

    let document =
        annotated("<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN (Registration) >>");
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(marks[0].name.as_deref(), Some("Registration"));

    let document = annotated(
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN /0123456789012345678901234567890123456789012345678901234567890123 >>",
    );
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(marks.len(), 1);

    let document = annotated("<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>");
    assert!(
        document
            .printer_mark_annotations(0)
            .expect("reads")
            .is_empty()
    );
}
