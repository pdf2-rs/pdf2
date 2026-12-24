//! A named destination key is a PDF text string (7.9.2), so lookup by the
//! decoded name must match the name `named_destinations` reports, not the
//! key's raw PDFDocEncoding or UTF-16BE bytes.

use pdf2::{DestinationKind, Document, LinkAction};

fn pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [<636166E9> [3 0 R /Fit]] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Dest <FEFF00630061006600E9> >>",
    ];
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
fn a_pdfdoc_encoded_name_tree_key_is_found_by_its_decoded_name() {
    let document = Document::open(pdf()).expect("opens");
    let destinations = document.named_destinations().expect("destinations");
    assert_eq!(destinations.len(), 1);
    assert_eq!(destinations[0].name, "café");
    assert_eq!(destinations[0].destination.page, Some(0));

    let found = document
        .named_destination("café")
        .expect("lookup")
        .expect("the decoded name is present");
    assert_eq!(found.name, "café");
    assert_eq!(found.destination.page, Some(0));
    assert_eq!(found.destination.kind, DestinationKind::Fit);
    assert!(document.has_named_destination("café").expect("lookup"));
}

#[test]
fn a_string_destination_decodes_its_name_before_lookup() {
    let document = Document::open(pdf()).expect("opens");
    let links = document.links().expect("links");
    assert_eq!(links.len(), 1);
    let LinkAction::GoTo(destination) = &links[0].1.action else {
        panic!("expected a GoTo destination, got {:?}", links[0].1.action);
    };
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, DestinationKind::Fit);
}
