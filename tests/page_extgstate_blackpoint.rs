//! Page `/Resources /ExtGState` `/UseBlackPtComp` (§8.4.5 Table 58):
//! reading and authoring.

use pdf2::{
    Dictionary, Document, ExtGStateBlackPointEntries, MutableDocument, Object,
    PageExtGStateBlackPointState,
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

fn entries(value: Option<&str>) -> ExtGStateBlackPointEntries {
    ExtGStateBlackPointEntries {
        use_black_point_compensation: value.map(str::to_string),
    }
}

#[test]
fn reads_values_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState << /On << /UseBlackPtComp /ON /CA 0.5 >> \
         /Off 6 0 R /Def << /UseBlackPtComp /Default >> /Absent << /CA 1 >> >> >>"
            .into(),
        "<< /UseBlackPtComp 7 0 R >>".into(),
        "/OFF".into(),
    ]));
    let states = doc
        .page_ext_gstate_black_point_states(0)
        .expect("reads states");
    assert_eq!(states.len(), 4);
    let find = |name: &str| {
        states
            .iter()
            .find(|state| state.name == name)
            .expect("named state")
    };
    assert_eq!(
        find("On").use_black_point_compensation.as_deref(),
        Some("ON")
    );
    assert_eq!(
        find("Off").use_black_point_compensation.as_deref(),
        Some("OFF")
    );
    assert_eq!(
        find("Def").use_black_point_compensation.as_deref(),
        Some("Default")
    );
    assert_eq!(find("Absent").use_black_point_compensation, None);
    let alias: &PageExtGStateBlackPointState = find("On");
    assert_eq!(alias.name, "On");
    assert!(
        doc.page_ext_gstate_black_point_states(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&one_page(
        "/ExtGState << /Null << /UseBlackPtComp null >> /NullState null >>",
    ));
    let states = doc.page_ext_gstate_black_point_states(0).expect("null");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].use_black_point_compensation, None);

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /UseBlackPtComp true >> >>",
        "/ExtGState << /GS << /UseBlackPtComp (ON) >> >>",
        "/ExtGState << /GS << /UseBlackPtComp /on >> >>",
        "/ExtGState << /GS << /UseBlackPtComp /On >> >>",
        "/ExtGState << /GS << /UseBlackPtComp /Off >> >>",
        "/ExtGState << /GS << /UseBlackPtComp / >> >>",
        "/ExtGState << / << /UseBlackPtComp /ON >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_black_point_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /UseBlackPtComp /ON >> >>"
        )))
        .page_ext_gstate_black_point_states(0)
        .is_err()
    );
    assert!(doc.page_ext_gstate_black_point_states(1).is_err());
}

#[test]
fn set_update_clear_preserves_other_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState << /GS << /CA 0.25 /OP true >> >> /ColorSpace << >> >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_black_point_compensation(0, "GS", &entries(Some("ON")))
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(
        state.get(b"UseBlackPtComp"),
        Some(&Object::Name(b"ON".to_vec()))
    );
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // The second page still shares the untouched original resources.
    assert!(
        state_bytes(&saved, 1, "GS")
            .expect("shared state")
            .get(b"UseBlackPtComp")
            .is_none()
    );

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_black_point_compensation(0, "GS", &entries(Some("Default")))
        .expect("updates");
    edit.set_page_ext_gstate_black_point_compensation(0, "GS2", &entries(Some("OFF")))
        .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        state_bytes(&saved, 0, "GS")
            .expect("state")
            .get(b"UseBlackPtComp"),
        Some(&Object::Name(b"Default".to_vec()))
    );
    assert_eq!(
        saved
            .page_ext_gstate_black_point_states(0)
            .expect("reads")
            .iter()
            .find(|s| s.name == "GS")
            .and_then(|s| s.use_black_point_compensation.clone())
            .as_deref(),
        Some("Default")
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_black_point_compensation(0, "GS")
        .expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert!(state.get(b"UseBlackPtComp").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // Clearing an entry-less state leaves it untouched, clearing again is fine.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_black_point_compensation(0, "GS")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS").is_some());
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_black_point_compensation(0, "GS2")
        .expect("clears only key");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS2").is_none());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_black_point_compensation(0, "GS2", &entries(Some("Default")))
        .expect("restores state");
    edit.set_page_ext_gstate_black_point_compensation(0, "GS2", &entries(None))
        .expect("removes entry");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(
        state_bytes(&saved, 0, "GS2")
            .expect("empty state")
            .get(b"UseBlackPtComp")
            .is_none()
    );
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc.page_ext_gstate_black_point_states(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    for value in ["", "on", "On", "Off", "true", "1"] {
        assert!(
            edit.set_page_ext_gstate_black_point_compensation(0, "GS", &entries(Some(value)))
                .is_err(),
            "{value}"
        );
    }
    assert!(
        edit.set_page_ext_gstate_black_point_compensation(1, "GS", &entries(Some("ON")))
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_black_point_compensation(0, "", &entries(Some("ON")))
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_black_point_compensation(0, &long_name, &entries(Some("ON")))
            .is_err()
    );
    assert!(
        edit.clear_page_ext_gstate_black_point_compensation(1, "GS")
            .is_err()
    );
    assert!(
        edit.clear_page_ext_gstate_black_point_compensation(0, "")
            .is_err()
    );
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved.page_ext_gstate_black_point_states(0).expect("reads");
    assert_eq!(before, after);
    assert_eq!(
        state_bytes(&saved, 0, "GS")
            .expect("state")
            .get(b"UseBlackPtComp"),
        None
    );

    let states = (0..=4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/ExtGState << {states} >>")));
    assert!(
        doc.page_ext_gstate_black_point_states(0)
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
        full.set_page_ext_gstate_black_point_compensation(0, "New", &entries(Some("ON")))
            .is_err()
    );
    full.set_page_ext_gstate_black_point_compensation(0, "G0", &entries(Some("ON")))
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    assert_eq!(
        state_bytes(&saved, 0, "G0")
            .expect("state")
            .get(b"UseBlackPtComp"),
        Some(&Object::Name(b"ON".to_vec()))
    );
}
