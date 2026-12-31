//! Page `/Resources /ExtGState` `/HTO` halftone origin entry (§8.4.5
//! Table 57): reading, validation and authoring.

use pdf2::{
    Dictionary, Document, ExtGStateHalftoneOriginEntries, ExtGStateHalftoneOriginState,
    MutableDocument, Object, PageExtGStateHalftoneOriginState,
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

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn one_page(resources: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << {resources} >> >>"
        ),
    ])
}

fn state_bytes(doc: &Document, page_index: usize, name: &str) -> Option<Dictionary> {
    let resources = doc.page(page_index).expect("page").resources?;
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

fn entries(origin: Option<[f64; 2]>) -> ExtGStateHalftoneOriginEntries {
    ExtGStateHalftoneOriginEntries {
        halftone_origin: origin,
    }
}

fn find<'a>(
    states: &'a [ExtGStateHalftoneOriginState],
    name: &str,
) -> &'a ExtGStateHalftoneOriginState {
    states
        .iter()
        .find(|state| state.name == name)
        .expect("named state")
}

#[test]
fn reads_values_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState 6 0 R >>".into(),
        "<< /GS1 7 0 R /GS2 << /HTO [10 20] /CA 0.5 >> /GS3 << /HTO 8 0 R >> \
         /GS4 << /HTO [1.5 9 0 R] >> /NullState null /Null << /HTO null >> >>"
            .into(),
        "<< /HTO 10 0 R /OP true >>".into(),
        "[12.5 -3]".into(),
        "-4".into(),
        "[1 -2.25]".into(),
    ]));
    let states = doc
        .page_ext_gstate_halftone_origin_states(0)
        .expect("reads states");
    assert_eq!(states.len(), 5);
    assert_eq!(find(&states, "GS1").halftone_origin, Some([1.0, -2.25]));
    assert_eq!(find(&states, "GS2").halftone_origin, Some([10.0, 20.0]));
    assert_eq!(find(&states, "GS3").halftone_origin, Some([12.5, -3.0]));
    assert_eq!(find(&states, "GS4").halftone_origin, Some([1.5, -4.0]));
    assert_eq!(find(&states, "Null").halftone_origin, None);
    let alias: &PageExtGStateHalftoneOriginState = find(&states, "GS2");
    assert_eq!(alias.name, "GS2");
    assert!(
        doc.page_ext_gstate_halftone_origin_states(1)
            .expect("missing resources")
            .is_empty()
    );
    assert!(doc.page_ext_gstate_halftone_origin_states(2).is_err());
    // Other state entries are left to their own readers.
    let print = doc.page_ext_gstate_print_states(0).expect("print states");
    let gs1 = print
        .iter()
        .find(|state| state.name == "GS1")
        .expect("GS1 print state");
    assert_eq!(gs1.overprint_stroke, Some(true));
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&one_page(
        "/ExtGState << /Null << /HTO null >> /NullState null >>",
    ));
    let states = doc.page_ext_gstate_halftone_origin_states(0).expect("null");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].halftone_origin, None);

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /HTO 42 >> >>",
        "/ExtGState << /GS << /HTO true >> >>",
        "/ExtGState << /GS << /HTO (1 2) >> >>",
        "/ExtGState << /GS << /HTO [1] >> >>",
        "/ExtGState << /GS << /HTO [1 2 3] >> >>",
        "/ExtGState << /GS << /HTO [1 (2)] >> >>",
        "/ExtGState << /GS << /HTO [1 null] >> >>",
        "/ExtGState << /GS << /HTO [1 true] >> >>",
        "/ExtGState << /GS << /HTO [1 [2]] >> >>",
        "/ExtGState << /<< /HTO [0 0] >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_halftone_origin_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /HTO [0 0] >> >>"
        )))
        .page_ext_gstate_halftone_origin_states(0)
        .is_err()
    );
    let many_states = (0..=4096)
        .map(|i| format!("/G{i} << /HTO [0 0] >>"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!("/ExtGState << {many_states} >>")))
            .page_ext_gstate_halftone_origin_states(0)
            .expect_err("4097 states exceed the cap")
            .to_string()
            .contains("4096")
    );
    let many_entries = (0..4096)
        .map(|i| format!("/K{i} {i}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!(
            "/ExtGState << /GS << /HTO [0 0] {many_entries} >> >>"
        )))
        .page_ext_gstate_halftone_origin_states(0)
        .expect_err("4097 state entries exceed the cap")
        .to_string()
        .contains("4096")
    );
}

#[test]
fn set_update_clear_preserves_other_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState << /GS << /CA 0.25 /OP true /HT /Default >> >> /ColorSpace << >> >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_halftone_origin(0, "GS", &entries(Some([1.5, -2.25])))
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(
        state.get(b"HTO"),
        Some(&Object::Array(vec![Object::Real(1.5), Object::Real(-2.25)]))
    );
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    assert_eq!(state.get(b"HT"), Some(&Object::Name(b"Default".to_vec())));
    // The second page still shares the untouched original resources.
    assert!(
        state_bytes(&saved, 1, "GS")
            .expect("shared state")
            .get(b"HTO")
            .is_none()
    );
    assert_eq!(
        saved
            .page_ext_gstate_halftone_origin_states(0)
            .expect("reads")
            .iter()
            .find(|s| s.name == "GS")
            .and_then(|s| s.halftone_origin),
        Some([1.5, -2.25])
    );

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_halftone_origin(0, "GS", &entries(Some([3.0, 4.0])))
        .expect("updates");
    edit.set_page_ext_gstate_halftone_origin(0, "GS2", &entries(Some([0.0, 0.0])))
        .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        state_bytes(&saved, 0, "GS").expect("state").get(b"HTO"),
        Some(&Object::Array(vec![Object::Real(3.0), Object::Real(4.0)]))
    );
    assert_eq!(
        state_bytes(&saved, 0, "GS2")
            .expect("created state")
            .get(b"HTO"),
        Some(&Object::Array(vec![Object::Real(0.0), Object::Real(0.0)]))
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_halftone_origin(0, "GS")
        .expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert!(state.get(b"HTO").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    assert_eq!(state.get(b"HT"), Some(&Object::Name(b"Default".to_vec())));
    // Clearing again, or a state without /HTO, is a no-op.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_halftone_origin(0, "GS")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS").is_some());
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_halftone_origin(0, "GS2")
        .expect("clears only key");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS2").is_none());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_halftone_origin(0, "GS2", &entries(Some([7.0, 8.0])))
        .expect("restores state");
    edit.set_page_ext_gstate_halftone_origin(0, "GS2", &entries(None))
        .expect("removes entry");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(
        state_bytes(&saved, 0, "GS2")
            .expect("empty state")
            .get(b"HTO")
            .is_none()
    );

    // A page without /Resources or /ExtGState gets both created.
    let bare = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]));
    let mut edit = MutableDocument::new(bare);
    edit.set_page_ext_gstate_halftone_origin(0, "New", &entries(Some([-1.25, 9.0])))
        .expect("creates resources");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved
            .page_ext_gstate_halftone_origin_states(0)
            .expect("reads")
            .iter()
            .find(|s| s.name == "New")
            .and_then(|s| s.halftone_origin),
        Some([-1.25, 9.0])
    );
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc
        .page_ext_gstate_halftone_origin_states(0)
        .expect("reads");
    let mut edit = MutableDocument::new(doc);
    for origin in [
        [f64::NAN, 0.0],
        [0.0, f64::NAN],
        [f64::INFINITY, 0.0],
        [0.0, f64::NEG_INFINITY],
    ] {
        assert!(
            edit.set_page_ext_gstate_halftone_origin(0, "GS", &entries(Some(origin)))
                .is_err(),
            "{origin:?}"
        );
    }
    assert!(
        edit.set_page_ext_gstate_halftone_origin(1, "GS", &entries(Some([0.0, 0.0])))
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_halftone_origin(0, "", &entries(Some([0.0, 0.0])))
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_halftone_origin(0, &long_name, &entries(Some([0.0, 0.0])))
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_halftone_origin(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_halftone_origin(0, "").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved
        .page_ext_gstate_halftone_origin_states(0)
        .expect("reads");
    assert_eq!(before, after);
    assert!(
        state_bytes(&saved, 0, "GS")
            .expect("state")
            .get(b"HTO")
            .is_none()
    );

    let malformed = [
        "/ExtGState << /GS << /HTO [1] /CA 0.5 >> >>",
        "/ExtGState << /GS << /HTO [1 2 3] >> >>",
        "/ExtGState << /GS << /HTO [1 (2)] >> >>",
        "/ExtGState << /GS << /OP (bad) >> >>",
        "/ExtGState << /GS << /HTO [0 0] >> /Other << /HTO 7 >> >>",
    ];
    for resources in malformed {
        let doc = open(&one_page(resources));
        let before = state_bytes(&doc, 0, "GS");
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_ext_gstate_halftone_origin(0, "GS", &entries(Some([1.0, 2.0])))
                .is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_halftone_origin(0, "GS").is_err(),
            "clear: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(state_bytes(&saved, 0, "GS"), before, "{resources}");
    }

    let states = (0..4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut full = MutableDocument::new(open(&one_page(&format!("/ExtGState << {states} >>"))));
    assert!(
        full.set_page_ext_gstate_halftone_origin(0, "New", &entries(Some([0.0, 0.0])))
            .is_err()
    );
    full.set_page_ext_gstate_halftone_origin(0, "G0", &entries(Some([0.0, 0.0])))
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    assert_eq!(
        state_bytes(&saved, 0, "G0").expect("state").get(b"HTO"),
        Some(&Object::Array(vec![Object::Real(0.0), Object::Real(0.0)]))
    );

    let state_entries = (0..4096)
        .map(|i| format!("/K{i} 1"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut full = MutableDocument::new(open(&one_page(&format!(
        "/ExtGState << /GS << {state_entries} >> >>"
    ))));
    assert!(
        full.set_page_ext_gstate_halftone_origin(0, "GS", &entries(Some([0.0, 0.0])))
            .is_err()
    );
    assert!(full.changes().is_empty());
}
