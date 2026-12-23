//! Action arrays are capped and read on demand, not resolved eagerly.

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

#[test]
fn oversized_hide_field_array_is_refused_before_resolving_entries() {
    // Missing references would fail resolution with Malformed; the entry
    // ceiling must be checked first so no entry is resolved at all.
    let entries = "99 0 R ".repeat(4097);
    let document = one_link(&format!("/S /Hide /T [{entries}]"));
    let error = only_action(&document).expect_err("over cap");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a /Hide action's /T entries",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn goto_r_destination_ignores_trailing_references() {
    // Only the first page and view kind are read; a trailing missing
    // reference must not be resolved.
    let document = one_link("/S /GoToR /F (other.pdf) /D [3 /Fit 99 0 R]");
    assert_eq!(
        only_action(&document).expect("action"),
        Action::GoToR {
            file: "other.pdf".into(),
            destination: RemoteDestination {
                page: Some(3),
                kind: DestinationKind::Fit,
                name: None,
            },
            new_window: false,
        }
    );
}

#[test]
fn goto_r_destination_reads_only_its_first_two_entries() {
    let entries = "99 0 R ".repeat(4097);
    let document = one_link(&format!("/S /GoToR /F (other.pdf) /D [2 /XYZ {entries}]"));
    assert_eq!(
        only_action(&document).expect("action"),
        Action::GoToR {
            file: "other.pdf".into(),
            destination: RemoteDestination {
                page: Some(2),
                kind: DestinationKind::Xyz,
                name: None,
            },
            new_window: false,
        }
    );
}

#[test]
fn scalar_action_fields_do_not_resolve_direct_arrays() {
    let document = one_link("/S /Named /N [99 0 R]");
    assert_eq!(
        only_action(&document).expect("action"),
        Action::Other("named")
    );
}
