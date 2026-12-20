fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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
fn output_intent_profiles_follow_declaration_order() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /S /GTS_PDFA1 /DestOutputProfile 4 0 R >> << /S /ISO_PDFE1 >> ] >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /N 4 >>",
        "ignored",
    ]))
    .expect("opens");
    let profiles: Vec<_> = document
        .output_intent_destination_profiles()
        .expect("profiles")
        .into_iter()
        .map(|id| id.map(|id| id.number))
        .collect();
    assert_eq!(profiles, vec![Some(4), None]);
}
