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
fn hidden_flag_edit_preserves_indirect_flag_bits() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [5 0 R] >>".into(),
        "1".into(),
        "<< /Type /Annot /Subtype /Text /Rect [10 10 20 20] /F 4 0 R >>".into(),
    ]);
    let document = Document::open(pdf).expect("open");
    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_hidden(0, 0, true)
        .expect("set hidden");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved).expect("reopen");
    let annotation = &reopened.annotations().expect("annotations")[0].1;
    assert_eq!(annotation.flags, 3);
}
