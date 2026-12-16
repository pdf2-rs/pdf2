use pdf2::Document;

#[test]
fn oversized_root_kids_array_is_refused_at_depth_zero() {
    let kids = "0 ".repeat(4097);
    let field = format!("<< /T (Root) /FT /Tx /Kids [{kids}] >>");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        field,
    ];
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
    let document = Document::open(out).expect("opens");
    for _ in 0..2 {
        let error = pdf2::fields(&document).expect_err("oversized /Kids is refused");
        assert!(
            matches!(
                error,
                pdf2::Error::TooMany {
                    what: "/Kids entries",
                    limit: 4096
                }
            ),
            "{error:?}"
        );
    }
}
