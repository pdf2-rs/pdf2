//! Annotation `/P` references to null objects are treated as absent, while a
//! non-null `/P` still names a valid page dictionary.

use pdf2::{AnnotationPageReference, Document, ObjectId};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

#[test]
fn null_references_are_absent_and_valid_page_is_resolved() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R 6 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P null >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P 7 0 R >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P 3 0 R >>".into(),
        "null".into(),
    ]);
    let document = Document::open(pdf).expect("opens");
    let references = document
        .page_annotation_page_references(0)
        .expect("references");
    assert_eq!(
        references,
        vec![
            None,
            None,
            Some(AnnotationPageReference {
                page: ObjectId::new(3, 0),
                page_index: Some(0),
            }),
        ]
    );
}
