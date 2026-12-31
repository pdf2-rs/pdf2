//! Optional content membership `/OCGs` resolve generation aliases to the
//! canonical object ids recorded by the cross-reference.

use pdf2::{Document, ObjectId};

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

fn membership_pdf(groups: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        format!("<< /Type /OCMD /OCGs {groups} >>"),
        "<< /OCGs [4 0 R] /D << /BaseState /ON >> >>".into(),
    ])
}

#[test]
fn generation_aliases_return_canonical_ocg_ids() {
    let document = Document::open(membership_pdf("[4 7 R]")).expect("opens");
    let membership = document
        .optional_content_membership(ObjectId::new(5, 0))
        .expect("read membership");
    assert_eq!(membership.groups, vec![ObjectId::new(4, 0)]);

    let document = Document::open(membership_pdf("4 65535 R")).expect("opens");
    let membership = document
        .optional_content_membership(ObjectId::new(5, 0))
        .expect("read membership");
    assert_eq!(membership.groups, vec![ObjectId::new(4, 0)]);
}
