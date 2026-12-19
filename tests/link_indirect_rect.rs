use pdf2::{Document, LinkAction};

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
fn link_reads_an_indirect_rectangle() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Link /Rect 5 0 R /Dest [3 0 R /Fit] >>".into(),
        "[20 30 10 15]".into(),
    ]);
    let document = Document::open(pdf).expect("open");
    let links = document.links().expect("links");
    assert_eq!(links.len(), 1);
    let link = &links[0].1;
    assert_eq!(
        (link.rect.x0, link.rect.y0, link.rect.x1, link.rect.y1),
        (10.0, 15.0, 20.0, 30.0)
    );
    assert!(matches!(&link.action, LinkAction::GoTo(destination) if destination.page == Some(0)));
}
