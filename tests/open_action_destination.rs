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
fn open_action_destination_round_trips() {
    let base = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(start) [3 0 R /Fit]] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ]))
    .expect("opens");
    let mut edit = pdf2::MutableDocument::new(base);
    edit.set_open_action_destination("start").expect("set");
    let document = pdf2::Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert!(matches!(
        document.open_action().expect("action"),
        Some(pdf2::LinkAction::GoTo(destination)) if destination.page == Some(0)
    ));
    let mut missing = pdf2::MutableDocument::new(document);
    assert!(missing.set_open_action_destination("missing").is_err());
}
