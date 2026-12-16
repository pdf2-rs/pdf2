use pdf2::{Document, LinkAction};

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
fn link_subtype_action_type_and_contents_resolve_indirect_objects() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype 5 0 R /Rect [1 2 30 40] /A << /S 6 0 R /URI (https://example.test/) >> /Contents 7 0 R >>",
        "/Link",
        "/URI",
        "(indirect contents)",
    ]))
    .expect("opens");
    let links = document.links().expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].1.contents.as_deref(), Some("indirect contents"));
    assert_eq!(
        links[0].1.action,
        LinkAction::Uri("https://example.test/".to_owned())
    );
}
