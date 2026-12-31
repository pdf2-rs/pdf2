//! Page `/Resources /ExtGState` authoring validates existing state entries
//! before mutating the document.

use pdf2::{
    Dictionary, Document, ExtGStateBlackPointEntries, ExtGStatePrintEntries, MutableDocument,
    Object,
};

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

fn one_page(resources: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << {resources} >> >>"
        ),
    ]))
    .expect("document opens")
}

fn state_bytes(doc: &Document, name: &str) -> Option<Dictionary> {
    let resources = doc.page(0).expect("page").resources?;
    let map = match resources.get(b"ExtGState")? {
        Object::Dictionary(map) => map.clone(),
        Object::Reference(id) => doc.get_object(*id).expect("map").as_dict().cloned()?,
        _ => return None,
    };
    match map.get(name.as_bytes())? {
        Object::Dictionary(state) => Some(state.clone()),
        Object::Reference(id) => doc.get_object(*id).expect("state").as_dict().cloned(),
        _ => None,
    }
}

fn black_point(value: Option<&str>) -> ExtGStateBlackPointEntries {
    ExtGStateBlackPointEntries {
        use_black_point_compensation: value.map(str::to_string),
    }
}

fn print_entries() -> ExtGStatePrintEntries {
    ExtGStatePrintEntries {
        overprint_stroke: Some(true),
        overprint_fill: Some(false),
        overprint_mode: Some(1),
        rendering_intent: Some("RelativeColorimetric".into()),
    }
}

#[test]
fn refuses_malformed_existing_state_entries_without_changing_document() {
    let malformed = [
        "/ExtGState << /GS << /OP (bad) /CA 0.5 >> >>",
        "/ExtGState << /GS << /OPM 7 >> >>",
        "/ExtGState << /GS << /UseBlackPtComp /On >> >>",
        "/ExtGState << /GS << /OP true >> /Other << /RI /Bad >> >>",
    ];
    for resources in malformed {
        let doc = one_page(resources);
        assert!(
            doc.page_ext_gstate_print_states(0).is_err()
                || doc.page_ext_gstate_black_point_states(0).is_err(),
            "{resources}"
        );
        let before = state_bytes(&doc, "GS");
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_ext_gstate_black_point_compensation(0, "GS", &black_point(Some("ON")))
                .is_err(),
            "set black point: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_black_point_compensation(0, "GS")
                .is_err(),
            "clear black point: {resources}"
        );
        assert!(
            edit.set_page_ext_gstate_print_state(0, "GS", &print_entries())
                .is_err(),
            "set print: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_print_state(0, "GS").is_err(),
            "clear print: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
        assert_eq!(state_bytes(&saved, "GS"), before, "{resources}");
    }
}

#[test]
fn validates_and_updates_valid_existing_state_entries() {
    let mut edit = MutableDocument::new(one_page(
        "/ExtGState << /GS << /OP true /CA 0.5 /TR /Identity >> >>",
    ));
    edit.set_page_ext_gstate_black_point_compensation(0, "GS", &black_point(Some("ON")))
        .expect("sets black point on valid state");
    edit.set_page_ext_gstate_print_state(0, "GS", &print_entries())
        .expect("sets print state on valid state");
    let saved = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
    let states = saved
        .page_ext_gstate_print_states(0)
        .expect("reopened print reader accepts");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].overprint_stroke, Some(true));
    assert_eq!(states[0].overprint_fill, Some(false));
    assert_eq!(states[0].overprint_mode, Some(1));
    assert_eq!(
        states[0].rendering_intent.as_deref(),
        Some("RelativeColorimetric")
    );
    assert!(states[0].has_transfer);
    let black = saved
        .page_ext_gstate_black_point_states(0)
        .expect("reopened black point reader accepts");
    assert_eq!(black[0].use_black_point_compensation.as_deref(), Some("ON"));
    let state = state_bytes(&saved, "GS").expect("state");
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));
    assert_eq!(state.get(b"TR"), Some(&Object::Name(b"Identity".to_vec())));
}
