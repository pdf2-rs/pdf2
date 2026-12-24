//! A `/Thread` action's `/D` may name the destination thread by its integer
//! index in the catalog's `/Threads` array (ISO 32000-2 Table 209).

use pdf2::{Action, Document};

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

fn action_with(thread_action: &str) -> Action {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << {thread_action} >> >>"),
    ]))
    .expect("opens");
    let page = document.page(0).expect("page");
    let links = document.link_actions_on(&page).expect("links");
    links[0].action.clone()
}

#[test]
fn a_thread_action_accepts_an_integer_thread_index() {
    assert_eq!(
        action_with("/S /Thread /D 2"),
        Action::Thread {
            file: None,
            thread: Some("2".into()),
        }
    );
}

#[test]
fn a_thread_action_distinguishes_a_missing_destination() {
    assert_eq!(action_with("/S /Thread"), Action::Other("thread"));
}
