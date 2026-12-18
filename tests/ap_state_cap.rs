use pdf2::{Document, Error, MutableDocument};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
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
fn set_button_refuses_an_oversized_state_dictionary() {
    let mut states = String::from("<< /On 6 0 R /Off 6 0 R ");
    for index in 0..4096 {
        states.push_str(&format!("/S{index} 6 0 R "));
    }
    states.push_str(">>");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_string(),
        "<< /Fields [5 0 R] >>".to_string(),
        format!(
            "<< /FT /Btn /T (Agree) /Subtype /Widget /Rect [0 0 10 10] /AP << /N {states} >> >>"
        ),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] >>".to_string(),
    ];
    let document = Document::open(pdf(&objects)).expect("opens");
    let mut edit = MutableDocument::new(document);
    let error = edit
        .set_button("Agree", "On")
        .expect_err("oversized state dictionary refused");
    assert!(
        matches!(error, Error::TooMany { .. }),
        "state ceiling: {error:?}"
    );
}
