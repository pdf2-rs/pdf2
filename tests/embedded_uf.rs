use pdf2::Document;

fn pdf(objects: &[&str]) -> Vec<u8> {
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
fn embedded_filename_prefers_uf_and_falls_back_to_f() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Names [(a.txt) 5 0 R (b.txt) 6 0 R] >>",
        "<< /Type /Filespec /F (fallback.txt) /UF (preferred.txt) /EF << /F 7 0 R >> >>",
        "<< /Type /Filespec /F (only-f.txt) /EF << /F 7 0 R >> >>",
        "<< /Length 2 >>\nstream\nhi\nendstream",
    ]))
    .expect("opens");
    let files = document.embedded_files().expect("files");
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].filename.as_deref(), Some("preferred.txt"));
    assert_eq!(files[1].filename.as_deref(), Some("only-f.txt"));
}
