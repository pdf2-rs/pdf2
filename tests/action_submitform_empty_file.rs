//! A `/SubmitForm` action's `/F` URL must be non-empty, matching the writer.

use pdf2::{Document, Error, SubmitFormAction};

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

fn with_action(action: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A << {action} >> >>"),
    ])
}

#[test]
fn empty_submit_form_file_is_malformed_and_non_empty_reads() {
    let bytes = with_action("/S /SubmitForm /F ()");
    let document = Document::open(&bytes[..]).expect("opens");
    let result = document.page_annotation_submit_form_actions(0);
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "expected malformed for empty /F, got {result:?}"
    );

    let bytes = with_action("/S /SubmitForm /F (https://example.test/submit)");
    let document = Document::open(&bytes[..]).expect("opens");
    let actions = document
        .page_annotation_submit_form_actions(0)
        .expect("reads non-empty /F");
    assert_eq!(
        actions,
        vec![Some(SubmitFormAction {
            file: "https://example.test/submit".to_owned(),
            fields: Vec::new(),
            flags: 0,
            charset: None,
        })]
    );
}
