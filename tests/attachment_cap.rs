use pdf2::{Document, Error, MutableDocument};

fn pdf_with_attachments(count: usize) -> Vec<u8> {
    let mut names = Vec::new();
    for index in 0..count {
        names.extend_from_slice(format!("(k{index}) 2 0 R ").as_bytes());
    }
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 3 0 R /Names << /EmbeddedFiles 4 0 R >> >>".to_vec(),
        b"<< /Type /Filespec /F (x) /EF << /F 5 0 R >> >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
        [b"<< /Names [ ".as_slice(), &names, b"] >>"].concat(),
        b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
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
fn attach_file_refuses_a_tree_that_is_already_full() {
    let bytes = pdf_with_attachments(4096);
    let document = Document::open(&bytes[..]).expect("open");
    let mut edit = MutableDocument::new(document);
    let error = edit
        .attach_file("new", b"data", None)
        .expect_err("full tree refused");
    assert!(
        matches!(error, Error::TooMany { .. }),
        "entry ceiling: {error:?}"
    );
}
