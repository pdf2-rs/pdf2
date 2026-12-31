//! Named pages name-tree node dictionary entry cap.

use pdf2::{Document, Error, ObjectId};
use std::fmt::Write as _;

const MAX_NAME_TREE_NODES: usize = 65_536;

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn base_objects() -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R /Names << /Pages 4 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]
}

#[test]
fn rejects_node_dictionary_with_too_many_entries() {
    let mut node = String::from("<< ");
    for index in 0..=MAX_NAME_TREE_NODES {
        write!(node, "/k{index} 0 ").expect("format");
    }
    node.push_str("/Names [] >>");
    let mut objects = base_objects();
    objects.push(node);
    let document = Document::open(pdf(&objects)).expect("opens");
    assert!(matches!(
        document.named_pages(),
        Err(Error::TooMany {
            limit: MAX_NAME_TREE_NODES,
            ..
        })
    ));
}

#[test]
fn reads_normal_named_pages() {
    let mut objects = base_objects();
    objects.push("<< /Names [(first) 3 0 R] >>".into());
    let document = Document::open(pdf(&objects)).expect("opens");
    let named = document.named_pages().expect("named pages");
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].name, "first");
    assert_eq!(named[0].page, Some(0));
    assert_eq!(named[0].page_ref, ObjectId::new(3, 0));
}
