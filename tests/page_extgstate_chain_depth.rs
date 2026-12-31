//! `/ExtGState` indirect reference chains resolve exactly 32 hops and reject a
//! 33rd, in both the reader and the authoring helper.

use pdf2::{Document, Error, ExtGStatePrintEntries, MutableDocument};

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

/// A one-page document whose `/Resources /ExtGState` is a chain of `hops`
/// indirect references ending in `<< /GS << /OP true >> >>`.
fn extgstate_chain(hops: usize) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /ExtGState 4 0 R >> >>"
            .to_owned(),
    ];
    // `/ExtGState 4 0 R` is the first hop; each reference object is another.
    let target = 3 + hops;
    for object in 4..target {
        objects.push(format!("{} 0 R", object + 1));
    }
    objects.push("<< /GS << /OP true >> >>".to_owned());
    pdf(&objects)
}

#[test]
fn reader_allows_32_hops_and_rejects_33() {
    let allowed = Document::open(extgstate_chain(32)).expect("opens");
    let states = allowed
        .page_ext_gstate_print_states(0)
        .expect("32 hops resolve");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].overprint_stroke, Some(true));

    let rejected = Document::open(extgstate_chain(33)).expect("opens");
    let result = rejected.page_ext_gstate_print_states(0);
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "expected malformed for 33 hops, got {result:?}"
    );
}

#[test]
fn editor_allows_32_hops_and_rejects_33() {
    let entries = ExtGStatePrintEntries {
        overprint_stroke: None,
        overprint_fill: None,
        overprint_mode: None,
        rendering_intent: None,
    };

    let allowed = Document::open(extgstate_chain(32)).expect("opens");
    let mut edit = MutableDocument::new(allowed);
    edit.set_page_ext_gstate_print_state(0, "GS", &entries)
        .expect("32 hops resolve");

    let rejected = Document::open(extgstate_chain(33)).expect("opens");
    let mut edit = MutableDocument::new(rejected);
    let result = edit.set_page_ext_gstate_print_state(0, "GS", &entries);
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "expected malformed for 33 hops, got {result:?}"
    );
}
