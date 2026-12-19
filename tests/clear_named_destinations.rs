use pdf2::{Document, MutableDocument, ObjectId};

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
fn clearing_destinations_preserves_other_name_trees() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Dests 5 0 R /JavaScript 6 0 R >>".into(),
        "<< /Names [(Go) [3 0 R /Fit]] >>".into(),
        "<< /Names [] >>".into(),
    ]);
    let document = Document::open(pdf).expect("open");
    let mut edit = MutableDocument::new(document);
    edit.clear_named_destinations().expect("clear");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert!(reopened.named_destinations().expect("dests").is_empty());
    let names = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("names object")
        .as_dict()
        .cloned()
        .expect("dictionary");
    assert!(names.contains_key(b"JavaScript"));
    assert!(!names.contains_key(b"Dests"));
}
