use pdf2::Document;

#[test]
fn oversized_choice_opt_array_is_refused() {
    let options = "(x) ".repeat(4097);
    let field = format!("<< /T (Choice) /FT /Ch /Opt [{options}] >>");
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
    let fields = pdf2::fields(&document).expect("fields");
    let error = fields[0]
        .choices(&document)
        .expect_err("oversized /Opt is refused");
    assert!(
        matches!(
            error,
            pdf2::Error::TooMany {
                what: "/Opt entries",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}
