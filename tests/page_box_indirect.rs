use pdf2::Document;

fn pdf(objects: &[&str]) -> Vec<u8> {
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
    out
}

#[test]
fn page_box_entries_resolve_indirect_numbers() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox 4 0 R >>",
        "[5 0 R 6 0 R 7 0 R 8 0 R]",
        "0",
        "0",
        "200",
        "300",
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    let boxes = document.page_boxes(&page).expect("boxes");
    let media = boxes.media_box.expect("media box");
    assert_eq!(
        (media.x0, media.y0, media.x1, media.y1),
        (0.0, 0.0, 200.0, 300.0)
    );
}
