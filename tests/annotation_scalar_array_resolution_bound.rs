//! Annotation /RT and /F readers do not resolve entries of direct arrays.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn annotated(annotation_extra: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /F 4 /RT /R >>".into(),
        format!(
            "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /IRT 4 0 R {annotation_extra} >>"
        ),
    ]))
    .expect("opens")
}

#[test]
fn annotation_reply_rt_array_is_not_resolved() {
    let document = annotated("/RT [99 0 R]");
    let error = document
        .page_annotation_replies(0)
        .expect_err("an array /RT is not R or G");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "an annotation /RT must be R or G"
        ),
        "{error:?}"
    );
}

#[test]
fn annotation_detail_flags_array_is_not_resolved() {
    let document = annotated("/F [99 0 R]");
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details.len(), 2);
    assert_eq!(details[1].flags, 0);
}
