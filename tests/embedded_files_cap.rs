use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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
fn embedded_files_name_tree_is_capped() {
    let pairs = (0..4097)
        .map(|index| format!("(f{index}) 4 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [ ".to_owned()
            + &pairs
            + " ] >> >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        "null".to_owned(),
        "<< /F (a) >>".to_owned(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.embedded_files(),
        Err(Error::TooMany {
            what: "embedded files",
            limit: 4096
        })
    ));
}
