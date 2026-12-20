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

fn null_is_absent(entry: &str, check: fn(&pdf2::Document) -> pdf2::Result<usize>) {
    for objects in [
        &[
            format!("<< /Type /Catalog /Pages 2 0 R /{entry} null >>"),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        ][..],
        &[
            format!("<< /Type /Catalog /Pages 2 0 R /{entry} 3 0 R >>"),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            "null".to_owned(),
        ][..],
    ] {
        let document =
            pdf2::Document::open(pdf(&objects.iter().map(String::as_str).collect::<Vec<_>>()))
                .expect("opens");
        assert_eq!(check(&document).expect("empty"), 0, "{entry}");
    }
}

#[test]
fn null_requirements_output_intents_and_af_are_absent() {
    null_is_absent("Requirements", |document| {
        document.requirements().map(|items| items.len())
    });
    null_is_absent("OutputIntents", |document| {
        document.output_intents().map(|items| items.len())
    });
    null_is_absent("AF", |document| {
        document.associated_files().map(|items| items.len())
    });
}
