//! Canonical object ids in the catalog `/Names /Renditions` name tree.

use pdf2::{Document, Error, ObjectId};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn pages_objects() -> [String; 2] {
    [
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]
}

fn media(name: &str) -> String {
    format!("<< /Type /Rendition /S /MR /N ({name}) >>")
}

#[test]
fn rendition_ids_are_canonicalized() {
    let [pages, page] = pages_objects();
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 1 R >>".into(),
        pages,
        page,
        "<< /Renditions 5 0 R >>".into(),
        "<< /Names [(a) 6 7 R] >>".into(),
        media("a"),
    ]);
    let document = Document::open(bytes).expect("opens");
    let rendition = document
        .named_rendition("a")
        .expect("rendition")
        .expect("present");
    assert_eq!(rendition.id, ObjectId::new(6, 0));
}

#[test]
fn generation_alias_visits_the_same_name_tree_node() {
    let [pages, page] = pages_objects();
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".into(),
        pages,
        page,
        "<< /Renditions 5 0 R >>".into(),
        "<< /Kids [6 0 R 6 5 R] >>".into(),
        "<< /Names [(a) 7 0 R] >>".into(),
        media("a"),
    ]);
    let document = Document::open(bytes).expect("opens");
    assert!(matches!(
        document.named_renditions(),
        Err(Error::Malformed { .. })
    ));
}
