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
fn null_annots_is_absent() {
    for objects in [
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots null >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots 4 0 R >>",
            "<< /Type /Page >>",
        ][..],
    ] {
        let objects: Vec<String> = objects.iter().map(|s| (*s).to_owned()).collect();
        let objects = if objects.len() == 4 {
            vec![
                objects[0].clone(),
                objects[1].clone(),
                objects[2].clone(),
                "null".to_owned(),
            ]
        } else {
            objects
        };
        let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
        let document = pdf2::Document::open(pdf(&objects)).expect("opens");
        assert_eq!(document.page_annotation_count(0).expect("count"), 0);
        assert!(document.annotations().expect("annotations").is_empty());
    }
}
