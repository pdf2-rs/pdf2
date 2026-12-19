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
fn null_metadata_is_absent() {
    let base = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "null",
    ];
    let document = pdf2::Document::open(pdf(&base)).expect("opens");
    assert_eq!(document.metadata_fields().expect("fields"), None);
    assert_eq!(document.metadata().expect("packet"), None);
    let direct = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata null >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ];
    let document = pdf2::Document::open(pdf(&direct)).expect("opens");
    assert_eq!(document.metadata_fields().expect("fields"), None);
}
