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
fn oversized_viewer_strings_are_refused_before_decode() {
    let long = "x".repeat(9000);
    let document = pdf2::Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Lang ({long}) >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
    ]))
    .expect("opens");
    assert!(matches!(
        document.document_language(),
        Err(pdf2::Error::TooMany {
            what: "a catalog string",
            ..
        })
    ));
    let document = pdf2::Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /Duplex ({long}) >> >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
    ]))
    .expect("opens");
    assert!(matches!(
        document.viewer_preferences(),
        Err(pdf2::Error::TooMany {
            what: "a viewer preference string",
            ..
        })
    ));
}
