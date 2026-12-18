use pdf2::{Document, Error};

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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
fn annotations_across_pages_are_capped() {
    let annots = format!("[{}]", "3 0 R ".repeat(4096));
    let mut objects = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..17).map(|index| format!("{} 0 R", index + 4)).collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count 17 >>",
        kids.join(" ")
    ));
    objects.push("<< /Type /Annot /Subtype /Square /Rect [0 0 1 1] >>".into());
    for _ in 0..17 {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots {annots} >>"
        ));
    }
    let pdf = build_pdf(&objects);
    let document = Document::open(pdf).expect("open");
    match document.annotations() {
        Err(Error::TooMany {
            what: "annotations and links across pages",
            limit: 65_536,
        }) => {}
        Err(error) => panic!("unexpected error: {error}"),
        Ok(annotations) => panic!("collected {} annotations", annotations.len()),
    }
}
