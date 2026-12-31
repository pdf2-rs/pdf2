//! Page `/Resources /ExtGState` `/FL` flatness tolerance (§8.4.5 Table 57):
//! reading and authoring.

use pdf2::{
    Dictionary, Document, ExtGStateFlatnessEntries, ExtGStatePrintEntries, MutableDocument, Object,
    PageExtGStateFlatnessState,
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

fn entries(flatness: Option<f64>) -> ExtGStateFlatnessEntries {
    ExtGStateFlatnessEntries { flatness }
}

#[test]
fn reads_values_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState << /Half << /FL 0.5 /CA 0.5 >> \
         /Indirect 6 0 R /One << /FL 1 >> /Zero << /FL 0 >> \
         /Large << /FL 150 >> /Null << /FL null >> /Absent << /CA 1 >> >> >>"
            .into(),
        "<< /FL 7 0 R >>".into(),
        "0.25".into(),
    ]));
    let states = doc
        .page_ext_gstate_flatness_states(0)
        .expect("reads states");
    assert_eq!(states.len(), 7);
    let find = |name: &str| {
        states
            .iter()
            .find(|state| state.name == name)
            .expect("named state")
    };
    assert_eq!(find("Half").flatness, Some(0.5));
    assert_eq!(find("Indirect").flatness, Some(0.25));
    assert_eq!(find("One").flatness, Some(1.0));
    assert_eq!(find("Zero").flatness, Some(0.0));
    assert_eq!(find("Large").flatness, Some(150.0));
    assert_eq!(find("Null").flatness, None);
    assert_eq!(find("Absent").flatness, None);
    let alias: &PageExtGStateFlatnessState = find("Half");
    assert_eq!(alias.name, "Half");
    assert!(
        doc.page_ext_gstate_flatness_states(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&one_page(
        "/ExtGState << /Null << /FL null >> /NullState null >>",
    ));
    let states = doc.page_ext_gstate_flatness_states(0).expect("null");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].flatness, None);

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /FL true >> >>",
        "/ExtGState << /GS << /FL (1) >> >>",
        "/ExtGState << /GS << /FL /1 >> >>",
        "/ExtGState << /GS << /FL -0.1 >> >>",
        "/ExtGState << /GS << /FL -1 >> >>",
        "/ExtGState << /GS << /FL [1] >> >>",
        "/ExtGState << / /FL 1 >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_flatness_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /FL 1 >> >>"
        )))
        .page_ext_gstate_flatness_states(0)
        .is_err()
    );
    assert!(doc.page_ext_gstate_flatness_states(1).is_err());
}

#[test]
fn set_update_clear_preserves_other_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState << /GS << /CA 0.25 /OP true /FL 2 >> >> /ColorSpace << >> >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_flatness(0, "GS", &entries(Some(0.75)))
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"FL"), Some(&Object::Real(0.75)));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // The second page still shares the untouched original resources.
    let shared = state_bytes(&saved, 1, "GS").expect("shared state");
    assert_eq!(shared.get(b"FL"), Some(&Object::Integer(2)));
    let states = saved.page_ext_gstate_flatness_states(0).expect("reads");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].flatness, Some(0.75));

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_flatness(0, "GS", &entries(None))
        .expect("removes");
    edit.set_page_ext_gstate_flatness(0, "GS2", &entries(Some(0.5)))
        .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(state.get(b"FL").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    let new_state = state_bytes(&saved, 0, "GS2").expect("new state");
    assert_eq!(new_state.get(b"FL"), Some(&Object::Real(0.5)));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_flatness(0, "GS2")
        .expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS2").is_none());

    // Clearing a state without /FL leaves it untouched; clear is idempotent.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_flatness(0, "GS")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_flatness(0, "GS2", &entries(Some(1.0)))
        .expect("restores state");
    edit.set_page_ext_gstate_flatness(0, "GS2", &entries(None))
        .expect("removes entries");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS2").expect("empty state");
    assert!(state.get(b"FL").is_none());
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc.page_ext_gstate_flatness_states(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    for value in [-0.1, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            edit.set_page_ext_gstate_flatness(0, "GS", &entries(Some(value)))
                .is_err(),
            "{value}"
        );
    }
    assert!(
        edit.set_page_ext_gstate_flatness(1, "GS", &entries(Some(0.5)))
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_flatness(0, "", &entries(Some(0.5)))
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_flatness(0, &long_name, &entries(Some(0.5)))
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_flatness(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_flatness(0, "").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved.page_ext_gstate_flatness_states(0).expect("reads");
    assert_eq!(before, after);
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(state.get(b"FL").is_none());

    let states = (0..=4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/ExtGState << {states} >>")));
    assert!(
        doc.page_ext_gstate_flatness_states(0)
            .expect_err("4097 entries exceed the cap")
            .to_string()
            .contains("4096")
    );
    let states = (0..4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut full = MutableDocument::new(open(&one_page(&format!("/ExtGState << {states} >>"))));
    assert!(
        full.set_page_ext_gstate_flatness(0, "New", &entries(Some(0.5)))
            .is_err()
    );
    full.set_page_ext_gstate_flatness(0, "G0", &entries(Some(0.5)))
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "G0").expect("state");
    assert_eq!(state.get(b"FL"), Some(&Object::Real(0.5)));
}

#[test]
fn malformed_existing_flatness_is_refused_on_authoring() {
    let malformed = [
        "/ExtGState << /GS << /FL -0.5 >> >>",
        "/ExtGState << /GS << /FL (flat) >> >>",
        "/ExtGState << /Other << /FL -1 >> /GS << /CA 1 >> >>",
    ];
    for resources in malformed {
        let doc = open(&one_page(resources));
        let before = state_bytes(&doc, 0, "GS");
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_ext_gstate_flatness(0, "GS", &entries(Some(0.5)))
                .is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_flatness(0, "GS").is_err(),
            "clear: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(state_bytes(&saved, 0, "GS"), before, "{resources}");
    }

    let mut edit = MutableDocument::new(open(&one_page(
        "/ExtGState << /GS << /FL 2 /CA 0.25 /OP true >> >>",
    )));
    edit.set_page_ext_gstate_print_state(
        0,
        "GS",
        &ExtGStatePrintEntries {
            overprint_mode: Some(1),
            ..ExtGStatePrintEntries::default()
        },
    )
    .expect("preserves valid flatness");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"FL"), Some(&Object::Integer(2)));
    assert_eq!(state.get(b"OPM"), Some(&Object::Integer(1)));
}
