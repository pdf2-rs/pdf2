//! Page `/Resources /ExtGState` `/BM` blend mode (§8.4.5 Table 57): reading
//! and authoring.

use pdf2::{
    Dictionary, Document, ExtGStateBlendEntries, MutableDocument, Object, PageExtGStateBlendState,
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

fn entries(blend_mode: Option<&str>) -> ExtGStateBlendEntries {
    ExtGStateBlendEntries {
        blend_mode: blend_mode.map(String::from),
    }
}

#[test]
fn reads_names_arrays_and_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState << /Name << /BM /Multiply /CA 0.5 >> \
         /Indirect 6 0 R \
         /Array << /BM [/Bogus /Screen /Multiply] >> \
         /IndirectArray << /BM [7 0 R 8 0 R] >> \
         /Unknown << /BM /Vivid >> \
         /Compatible << /BM /Compatible >> \
         /Null << /BM null >> /Absent << /CA 1 >> >> >>"
            .into(),
        "<< /BM 9 0 R >>".into(),
        "/Bogus".into(),
        "10 0 R".into(),
        "/Difference".into(),
        "/HardLight".into(),
    ]));
    let states = doc.page_ext_gstate_blend_states(0).expect("reads states");
    assert_eq!(states.len(), 8);
    let find = |name: &str| {
        states
            .iter()
            .find(|state| state.name == name)
            .expect("named state")
    };
    assert_eq!(find("Name").blend_mode.as_deref(), Some("Multiply"));
    assert_eq!(find("Indirect").blend_mode.as_deref(), Some("Difference"));
    assert_eq!(find("Array").blend_mode.as_deref(), Some("Screen"));
    assert_eq!(
        find("IndirectArray").blend_mode.as_deref(),
        Some("HardLight")
    );
    assert_eq!(find("Unknown").blend_mode, None);
    assert_eq!(find("Compatible").blend_mode, None);
    assert_eq!(find("Null").blend_mode, None);
    assert_eq!(find("Absent").blend_mode, None);
    let alias: &PageExtGStateBlendState = find("Name");
    assert_eq!(alias.name, "Name");
    assert!(
        doc.page_ext_gstate_blend_states(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn skips_non_name_array_entries_and_stops_at_the_array_cap() {
    let doc = open(&one_page(
        "/ExtGState << /Mixed << /BM [42 /Bogus (Screen) /Overlay] >> \
         /Terminated << /BM [/Normal [99 0 R]] >> >>",
    ));
    let states = doc.page_ext_gstate_blend_states(0).expect("reads");
    assert_eq!(states[0].blend_mode.as_deref(), Some("Overlay"));
    assert_eq!(states[1].blend_mode.as_deref(), Some("Normal"));

    let skipped = "/Bogus ".repeat(4096);
    let resources = format!("/ExtGState << /Capped << /BM [{skipped}/Multiply] >> >>");
    let doc = open(&one_page(&resources));
    let states = doc.page_ext_gstate_blend_states(0).expect("reads capped");
    assert_eq!(states[0].blend_mode, None);
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&one_page(
        "/ExtGState << /Null << /BM null >> /NullState null >>",
    ));
    let states = doc.page_ext_gstate_blend_states(0).expect("null");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].blend_mode, None);

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /BM 42 >> >>",
        "/ExtGState << /GS << /BM true >> >>",
        "/ExtGState << /GS << /BM (Multiply) >> >>",
        "/ExtGState << /GS << /BM << >> >> >>",
        "/ExtGState << / << /BM /Normal >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_blend_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /BM /Normal >> >>"
        )))
        .page_ext_gstate_blend_states(0)
        .is_err()
    );
    assert!(doc.page_ext_gstate_blend_states(1).is_err());
}

#[test]
fn set_update_clear_preserves_other_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState << /GS << /CA 0.25 /OP true /BM /Normal >> >> /ColorSpace << >> >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_blend(0, "GS", &entries(Some("Multiply")))
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"BM"), Some(&Object::name("Multiply")));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // The second page still shares the untouched original resources.
    let shared = state_bytes(&saved, 1, "GS").expect("shared state");
    assert_eq!(shared.get(b"BM"), Some(&Object::name("Normal")));
    let states = saved.page_ext_gstate_blend_states(0).expect("reads");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].blend_mode.as_deref(), Some("Multiply"));

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_blend(0, "GS", &entries(None))
        .expect("removes");
    edit.set_page_ext_gstate_blend(0, "GS2", &entries(Some("Screen")))
        .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(state.get(b"BM").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    let new_state = state_bytes(&saved, 0, "GS2").expect("new state");
    assert_eq!(new_state.get(b"BM"), Some(&Object::name("Screen")));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_blend(0, "GS").expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert!(state.get(b"BM").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_blend(0, "GS")
        .expect("idempotent");
    edit.clear_page_ext_gstate_blend(0, "GS2")
        .expect("removes empty state");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS").is_some());
    assert!(state_bytes(&saved, 0, "GS2").is_none());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_blend(0, "GS3", &entries(None))
        .expect("creates empty state");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS3").expect("empty state");
    assert!(state.entries().is_empty());
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc.page_ext_gstate_blend_states(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    for value in ["Vivid", "Compatible", "", "multiply", "Normal "] {
        assert!(
            edit.set_page_ext_gstate_blend(0, "GS", &entries(Some(value)))
                .is_err(),
            "{value}"
        );
    }
    assert!(
        edit.set_page_ext_gstate_blend(1, "GS", &entries(Some("Multiply")))
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_blend(0, "", &entries(Some("Multiply")))
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_blend(0, &long_name, &entries(Some("Multiply")))
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_blend(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_blend(0, "").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved.page_ext_gstate_blend_states(0).expect("reads");
    assert_eq!(before, after);
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(state.get(b"BM").is_none());

    let states = (0..=4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/ExtGState << {states} >>")));
    assert!(
        doc.page_ext_gstate_blend_states(0)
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
        full.set_page_ext_gstate_blend(0, "New", &entries(Some("Multiply")))
            .is_err()
    );
    full.set_page_ext_gstate_blend(0, "G0", &entries(Some("Multiply")))
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "G0").expect("state");
    assert_eq!(state.get(b"BM"), Some(&Object::name("Multiply")));
}

#[test]
fn authoring_refuses_malformed_existing_blend_entries() {
    let malformed = [
        "/ExtGState << /GS << /BM 42 >> >>",
        "/ExtGState << /GS << /BM (Multiply) >> >>",
        "/ExtGState << /GS << /BM true >> >>",
    ];
    for resources in malformed {
        let doc = open(&one_page(resources));
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_ext_gstate_blend(0, "GS", &entries(Some("Multiply")))
                .is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_blend(0, "GS").is_err(),
            "clear: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
    }

    let mut edit = MutableDocument::new(open(&one_page(
        "/ExtGState << /GS << /BM /Normal /CA 0.5 >> >>",
    )));
    edit.set_page_ext_gstate_blend(0, "GS", &entries(Some("ColorBurn")))
        .expect("updates valid state");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"BM"), Some(&Object::name("ColorBurn")));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));
}
