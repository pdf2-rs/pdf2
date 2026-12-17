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
fn declared_page_count_resolves_an_indirect_count() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 4 0 R >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "1",
    ]))
    .expect("opens");
    assert_eq!(document.declared_page_count().expect("count"), 1);
}

#[test]
fn max_length_resolves_indirect_values_on_field_and_widget() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /T (field) /FT /Tx /Kids [5 0 R] >>",
        "<< /Subtype /Widget /Rect [0 0 100 20] /MaxLen 6 0 R >>",
        "12",
    ]))
    .expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].max_length(&document).expect("max"), Some(12));
}

#[test]
fn embedded_file_name_tree_resolves_indirect_names_and_kids() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Kids 5 0 R >>",
        "[6 0 R]",
        "<< /Names 7 0 R >>",
        "[ (file.txt) 8 0 R ]",
        "<< /Type /Filespec /F (file.txt) /EF << /F 9 0 R >> >>",
        "<< /Length 5 >>\nstream\nhello\nendstream",
    ]))
    .expect("opens");
    let files = document.embedded_files().expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].filename.as_deref(), Some("file.txt"));
    assert_eq!(
        document
            .embedded_file_data(&files[0])
            .expect("data")
            .as_slice(),
        b"hello"
    );
}
