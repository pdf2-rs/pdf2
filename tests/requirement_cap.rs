use pdf2::{Document, Error};

fn pdf(bodies: &[String]) -> Vec<u8> {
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
fn an_oversized_requirement_dictionary_is_refused() {
    let mut requirement = String::from("<< /S /Test");
    for index in 0..4096 {
        requirement.push_str(&format!(" /K{index} 0"));
    }
    requirement.push_str(" >>");
    let bytes = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Requirements [{requirement}] >>"),
        r"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        r"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
    ]);
    let document = Document::open(bytes).expect("opens");
    let error = document
        .requirements()
        .expect_err("an oversized requirement is refused");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "/Requirements entry dictionary entries",
            limit: 4096
        }
    ));
}
