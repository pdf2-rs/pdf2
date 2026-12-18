use pdf2::Document;

fn pdf(bodies: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            bodies.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn embedded_files_resolves_indirect_name_tree_keys() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Names [5 0 R 6 0 R] >>",
        "(payload)",
        "<< /Type /Filespec /F (a.txt) /EF << /F 7 0 R >> >>",
        "<< /Length 3 >>\nstream\nabc\nendstream",
    ]);
    let document = Document::open(bytes).expect("opens");
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "payload");
    assert_eq!(files[0].filename.as_deref(), Some("a.txt"));
}
