//! A `/GoToR` destination array reads its first two entries on demand and never
//! expands a nested direct array, which would resolve every referenced entry.

use pdf2::{Action, DestinationKind, Document, Error, RemoteDestination};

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

fn one_link(action: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << {action} >> >>"),
    ]))
    .expect("opens")
}

fn only_action(document: &Document) -> Result<Action, Error> {
    let page = document.page(0).expect("page");
    let links = document.link_actions_on(&page)?;
    assert_eq!(links.len(), 1);
    Ok(links[0].action.clone())
}

fn assert_unknown_destination(action: &Action, page: Option<usize>) {
    assert_eq!(
        action,
        &Action::GoToR {
            file: "other.pdf".into(),
            destination: RemoteDestination {
                page,
                kind: DestinationKind::Unknown,
                name: None,
            },
            new_window: false,
        }
    );
}

#[test]
fn goto_r_destination_ignores_a_nested_first_entry_array() {
    // The first entry is not a page or name; its nested missing reference must
    // not be resolved while classifying it.
    let document = one_link("/S /GoToR /F (other.pdf) /D [[99 0 R]]");
    assert_unknown_destination(&only_action(&document).expect("action"), None);
}

#[test]
fn goto_r_destination_ignores_a_nested_kind_entry_array() {
    // The second entry is not a view kind; its nested missing reference must
    // not be resolved while classifying it.
    let document = one_link("/S /GoToR /F (other.pdf) /D [2 [99 0 R]]");
    assert_unknown_destination(&only_action(&document).expect("action"), Some(2));
}
