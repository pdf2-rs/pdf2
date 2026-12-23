//! A named destination looked up by name (an outline `/Dest /Go`, a link
//! `/Dest /Go` or `/OpenAction /Go`) resolves an indirect view name in its
//! explicit array (12.3.2): `/Dests << /Go [page 4 0 R] >>` where object 4 is
//! `/XYZ`.

use pdf2::{DestinationKind, Document, LinkAction};

fn pdf(objects: &[&str]) -> Vec<u8> {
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

fn document() -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /Go [3 0 R 4 0 R] >> /Outlines 5 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [7 0 R] >>",
        "/XYZ",
        "<< /Type /Outlines /First 6 0 R /Last 6 0 R /Count 1 >>",
        "<< /Title (Go) /Parent 5 0 R /Dest /Go >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Dest /Go >>",
    ]))
    .expect("opens")
}

#[test]
fn a_link_named_destination_resolves_an_indirect_view_name() {
    let document = document();
    let links = document.links().expect("links");
    assert_eq!(links.len(), 1);
    let LinkAction::GoTo(destination) = &links[0].1.action else {
        panic!("expected a GoTo link, got {:?}", links[0].1.action);
    };
    assert_eq!(destination.page, Some(0));
    assert_eq!(
        destination.kind,
        DestinationKind::Xyz,
        "the array's indirect view name is resolved"
    );
}

#[test]
fn outline_named_destination_resolves_an_indirect_view_name() {
    let document = document();
    let outlines = document.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1);
    let destination = outlines[0].destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, DestinationKind::Xyz);
}
