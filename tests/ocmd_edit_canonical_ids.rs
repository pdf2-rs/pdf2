//! Optional content membership edits address canonical object ids and write
//! canonical `/OCGs` references when callers use stale generations.

use pdf2::{Document, MutableDocument, Object, ObjectId, OptionalContentMembershipPolicy};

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

fn membership_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /Type /OCMD /OCGs [4 0 R 5 0 R] >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> >>".into(),
    ])
}

#[test]
fn edits_with_generation_aliases_use_canonical_ids() {
    let document = Document::open(membership_pdf()).expect("opens");
    let mut edit = MutableDocument::new(document);
    edit.set_optional_content_membership_policy(
        ObjectId::new(6, 0),
        Some(OptionalContentMembershipPolicy::AnyOff),
    )
    .expect("set policy");
    edit.set_optional_content_membership_groups(ObjectId::new(6, 5), Some(&[ObjectId::new(5, 7)]))
        .expect("set groups");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let membership = reopened
        .optional_content_membership(ObjectId::new(6, 0))
        .expect("read membership");
    assert_eq!(membership.policy, OptionalContentMembershipPolicy::AnyOff);
    assert_eq!(membership.groups, vec![ObjectId::new(5, 0)]);
    let dict = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("membership object")
        .as_dict()
        .cloned()
        .expect("membership dictionary");
    assert!(matches!(
        dict.get(b"OCGs"),
        Some(Object::Array(items))
            if items == &[Object::Reference(ObjectId::new(5, 0))]
    ));
}
