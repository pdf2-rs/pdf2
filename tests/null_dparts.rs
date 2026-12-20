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
fn null_dparts_is_absent() {
    for objects in [
        &[
            "<< /Type /Catalog /Pages 2 0 R /DPartRoot << /DPartRootNode 3 0 R >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /DPart /DParts null >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /DPartRoot << /DPartRootNode 3 0 R >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /DPart /DParts 4 0 R >>",
            "null",
        ][..],
    ] {
        let document = pdf2::Document::open(pdf(objects)).expect("opens");
        let parts = document.document_parts().expect("parts");
        assert_eq!(parts.len(), 1);
        assert!(parts[0].children.is_empty());
    }
}
