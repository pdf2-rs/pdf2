use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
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

#[test]
fn oversized_annotation_subtype_is_refused() {
    let long = "x".repeat(4097);
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /{long} /Rect [0 0 10 10] >>"),
    ]))
    .expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.annotations_on(&page),
        Err(Error::TooMany {
            what: "a name-key string",
            ..
        })
    ));
}

#[test]
fn oversized_form_field_name_is_refused() {
    let long = "x".repeat(4097);
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        format!("<< /T ({long}) >>"),
    ]))
    .expect("opens");
    assert!(matches!(
        pdf2::field(&document, "target"),
        Err(Error::TooMany {
            what: "a text string",
            ..
        })
    ));
}
