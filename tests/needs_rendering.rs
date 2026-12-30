fn pdf(catalog_extra: &str) -> Vec<u8> {
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra}>>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
    ];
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
fn absent_or_null_needs_rendering_is_false() {
    let document = pdf2::Document::open(pdf("")).expect("opens");
    assert!(!document.needs_rendering().expect("read"));
    let null = pdf2::Document::open(pdf("/NeedsRendering null ")).expect("opens");
    assert!(!null.needs_rendering().expect("read"));
}

#[test]
fn set_needs_rendering_true_round_trips_and_clear_removes_it() {
    let base = pdf2::Document::open(pdf("")).expect("opens");
    let mut edit = pdf2::MutableDocument::new(base);
    edit.set_needs_rendering(true).expect("set");
    let saved = pdf2::Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert!(saved.needs_rendering().expect("read"));

    let mut clear = pdf2::MutableDocument::new(saved);
    clear.set_needs_rendering(false).expect("clear");
    let cleared = pdf2::Document::open(clear.save_incremental().expect("save")).expect("reopens");
    assert!(!cleared.needs_rendering().expect("read"));
    let catalog = cleared.catalog_dict().expect("catalog");
    assert!(!catalog.contains_key(b"NeedsRendering"));
}

#[test]
fn non_boolean_needs_rendering_is_malformed() {
    let document = pdf2::Document::open(pdf("/NeedsRendering /Yes ")).expect("opens");
    assert!(matches!(
        document.needs_rendering(),
        Err(pdf2::Error::Malformed { .. })
    ));
}
