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
fn oversized_embedded_name_tree_is_refused() {
    let pairs: String = (0..4097)
        .map(|index| format!("(f{index}) 3 0 R "))
        .collect();
    let document = pdf2::Document::open(pdf(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [{pairs}] >> >> >>"
        ),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        "<< /Type /Filespec /F (old) >>".to_owned(),
    ]))
    .expect("opens");
    let mut edit = pdf2::MutableDocument::new(document);
    assert!(matches!(
        edit.attach_file("new", b"x", None),
        Err(pdf2::Error::TooMany {
            what: "an /EmbeddedFiles name tree's entries",
            ..
        })
    ));
}
