//! Named-destination readers refuse direct arrays without resolving their
//! entries first.

use pdf2::{DestinationKind, Document, Error};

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

fn catalog(extra: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R {extra} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

#[test]
fn dests_direct_array_is_ignored_without_resolving_entries() {
    let document = catalog("/Dests [99 0 R]");
    assert!(
        document
            .named_destinations()
            .expect("no destinations")
            .is_empty()
    );
    assert!(document.named_destination("A").expect("lookup").is_none());
}

#[test]
fn names_direct_array_is_ignored_without_resolving_entries() {
    let document = catalog("/Names [99 0 R]");
    assert!(
        document
            .named_destinations()
            .expect("no destinations")
            .is_empty()
    );
    assert!(document.named_destination("A").expect("lookup").is_none());
}

#[test]
fn names_dests_direct_array_is_ignored_without_resolving_entries() {
    let document = catalog("/Names << /Dests [99 0 R] >>");
    assert!(
        document
            .named_destinations()
            .expect("no destinations")
            .is_empty()
    );
    assert!(document.named_destination("A").expect("lookup").is_none());
}

#[test]
fn name_tree_key_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/Names << /Dests << /Names [[99 0 R] [3 0 R /Fit]] >> >>");
    let error = document
        .named_destinations()
        .expect_err("the key is not a string");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "a name tree key is not a string"
        ),
        "{error:?}"
    );
}

#[test]
fn destination_array_kind_direct_array_is_unknown_without_resolving_entries() {
    let document = catalog("/Dests << /A [3 0 R [99 0 R]] >>");
    let destinations = document.named_destinations().expect("one destination");
    assert_eq!(destinations.len(), 1);
    assert_eq!(destinations[0].name, "A");
    assert_eq!(destinations[0].destination.kind, DestinationKind::Unknown);
}

#[test]
fn outline_action_direct_array_is_not_a_goto_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Outlines /First 5 0 R >>".into(),
        "<< /Title (Top) /A [99 0 R] >>".into(),
    ]))
    .expect("opens");
    let outlines = document.outlines().expect("one outline item");
    assert_eq!(outlines.len(), 1);
    assert!(outlines[0].destination.is_none());
}
