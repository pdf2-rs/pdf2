use pdf2::{Document, MutableDocument};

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
fn inverted_annotation_rect_is_normalised() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [10 10 20 20] >>".into(),
    ]);
    let document = Document::open(pdf).expect("open");
    let mut edit = MutableDocument::new(document);
    let inverted = pdf2::Rect {
        x0: 20.0,
        y0: 30.0,
        x1: 10.0,
        y1: 15.0,
    };
    edit.set_page_annotation_rect(0, 0, inverted)
        .expect("set rect");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let object = reopened
        .get_object(pdf2::ObjectId::new(4, 0))
        .expect("object");
    let values = object
        .as_dict()
        .and_then(|dict| dict.get(b"Rect"))
        .and_then(pdf2::Object::as_array)
        .expect("rect array");
    let numbers: Vec<f64> = values
        .iter()
        .map(|value| value.as_real().unwrap_or_default())
        .collect();
    assert_eq!(numbers, vec![10.0, 15.0, 20.0, 30.0]);
}
