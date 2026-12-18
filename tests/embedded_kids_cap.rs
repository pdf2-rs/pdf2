use pdf2::{Document, Error, MutableDocument};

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
fn embedded_name_tree_children_are_capped() {
    let kids = format!("[{}]", "4 0 R ".repeat(4097));
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 3 0 R >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        format!("<< /Kids {kids} >>"),
        "<< /Kids [] >>".into(),
    ]);
    let document = Document::open(pdf).expect("open");
    let mut edit = MutableDocument::new(document);
    assert!(matches!(
        edit.attach_file("note.txt", b"hi", None),
        Err(Error::TooMany {
            what: "an /EmbeddedFiles name tree's children",
            limit: 4096
        })
    ));
}
