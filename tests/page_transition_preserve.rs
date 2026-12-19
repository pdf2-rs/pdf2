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
fn setting_transition_preserves_other_keys() {
    let base = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Trans << /S /Wipe /Dm /H /M /In /Di 0 >> >>",
    ]))
    .expect("opens");
    let mut edit = pdf2::MutableDocument::new(base);
    edit.set_page_transition(0, Some("Split"), Some(1.5))
        .expect("set");
    let document = pdf2::Document::open(edit.save_incremental().expect("save")).expect("reopens");
    let transition = document.page_transition(0).expect("read").expect("present");
    assert_eq!(transition.style.as_deref(), Some("Split"));
    assert_eq!(transition.duration, Some(1.5));
    assert_eq!(transition.dimension.as_deref(), Some("H"));
    assert_eq!(transition.motion.as_deref(), Some("In"));
    assert_eq!(transition.direction.as_deref(), Some("0"));
}
