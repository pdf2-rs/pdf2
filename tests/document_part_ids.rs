fn pdf(objects: &[&str]) -> Vec<u8> {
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
fn document_part_ids_follow_tree_order() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /DPartRoot << /DPartRootNode 4 0 R >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "/Type /Page",
        "<< /Type /DPart /DParts [5 0 R] >>",
        "<< /Type /DPart /Parent 4 0 R >>",
    ]))
    .expect("opens");
    let ids = document.document_part_ids().expect("ids");
    assert_eq!(ids.len(), 2);
    assert!(ids.iter().all(Option::is_some));
}
