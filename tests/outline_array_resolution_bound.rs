//! Outline item readers ignore non-scalar entries without resolving their
//! array items.

use pdf2::Document;

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn outline(item: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Outlines /First 5 0 R >>".into(),
        format!("<< {item} >>"),
    ]))
    .expect("opens")
}

#[test]
fn outline_title_direct_array_is_empty_without_resolving_entries() {
    let outlines = outline("/Title [99 0 R]").outlines().expect("one item");
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].title, "");
}

#[test]
fn outline_count_direct_array_is_closed_without_resolving_entries() {
    let outlines = outline("/Title (Top) /Count [99 0 R]")
        .outlines()
        .expect("one item");
    assert!(!outlines[0].open);
}

#[test]
fn outline_flags_direct_array_is_plain_without_resolving_entries() {
    let outlines = outline("/Title (Top) /F [99 0 R]")
        .outlines()
        .expect("one item");
    assert!(!outlines[0].bold);
    assert!(!outlines[0].italic);
}

#[test]
fn outline_action_subtype_direct_array_is_not_goto_without_resolving_entries() {
    let outlines = outline("/Title (Top) /A << /S [99 0 R] /D [3 0 R /Fit] >>")
        .outlines()
        .expect("one item");
    assert!(outlines[0].destination.is_none());
}
