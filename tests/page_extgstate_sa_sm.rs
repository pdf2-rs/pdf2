//! Page `/Resources /ExtGState` `/SA` automatic stroke adjustment and `/SM`
//! smoothness tolerance (§8.4.5 Table 57): reading and authoring.

use pdf2::{
    Dictionary, Document, ExtGStateBlackPointEntries, ExtGStatePrintEntries,
    ExtGStateStrokeAdjustEntries, MutableDocument, Object, PageExtGStateStrokeAdjustState,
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

fn entries(stroke_adjust: Option<bool>, smoothness: Option<f64>) -> ExtGStateStrokeAdjustEntries {
    ExtGStateStrokeAdjustEntries {
        stroke_adjust,
        smoothness,
    }
}

#[test]
fn reads_values_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState << /On << /SA true /SM 0.5 /CA 0.5 >> \
         /Off 6 0 R /Int << /SM 1 >> /Zero << /SA false /SM 0 >> \
         /Null << /SA null /SM null >> /Absent << /CA 1 >> >> >>"
            .into(),
        "<< /SA 7 0 R /SM 8 0 R >>".into(),
        "false".into(),
        "0.25".into(),
    ]));
    let states = doc
        .page_ext_gstate_stroke_adjust_states(0)
        .expect("reads states");
    assert_eq!(states.len(), 6);
    let find = |name: &str| {
        states
            .iter()
            .find(|state| state.name == name)
            .expect("named state")
    };
    assert_eq!(find("On").stroke_adjust, Some(true));
    assert_eq!(find("On").smoothness, Some(0.5));
    assert_eq!(find("Off").stroke_adjust, Some(false));
    assert_eq!(find("Off").smoothness, Some(0.25));
    assert_eq!(find("Int").smoothness, Some(1.0));
    assert_eq!(find("Zero").stroke_adjust, Some(false));
    assert_eq!(find("Zero").smoothness, Some(0.0));
    assert_eq!(find("Null").stroke_adjust, None);
    assert_eq!(find("Null").smoothness, None);
    assert_eq!(find("Absent").stroke_adjust, None);
    assert_eq!(find("Absent").smoothness, None);
    let alias: &PageExtGStateStrokeAdjustState = find("On");
    assert_eq!(alias.name, "On");
    assert!(
        doc.page_ext_gstate_stroke_adjust_states(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&one_page(
        "/ExtGState << /Null << /SA null /SM null >> /NullState null >>",
    ));
    let states = doc.page_ext_gstate_stroke_adjust_states(0).expect("null");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].stroke_adjust, None);
    assert_eq!(states[0].smoothness, None);

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /SA 1 >> >>",
        "/ExtGState << /GS << /SA (true) >> >>",
        "/ExtGState << /GS << /SA /true >> >>",
        "/ExtGState << /GS << /SM true >> >>",
        "/ExtGState << /GS << /SM (0.5) >> >>",
        "/ExtGState << /GS << /SM /0.5 >> >>",
        "/ExtGState << /GS << /SM -0.1 >> >>",
        "/ExtGState << /GS << /SM 1.5 >> >>",
        "/ExtGState << / << /SA true >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_stroke_adjust_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /SA true >> >>"
        )))
        .page_ext_gstate_stroke_adjust_states(0)
        .is_err()
    );
    assert!(doc.page_ext_gstate_stroke_adjust_states(1).is_err());
}

#[test]
fn set_update_clear_preserves_other_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState << /GS << /CA 0.25 /OP true /SM 0.5 >> >> /ColorSpace << >> >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_stroke_adjust(0, "GS", &entries(Some(true), Some(0.25)))
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"SA"), Some(&Object::Boolean(true)));
    assert_eq!(state.get(b"SM"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // The second page still shares the untouched original resources.
    let shared = state_bytes(&saved, 1, "GS").expect("shared state");
    assert!(shared.get(b"SA").is_none());
    assert_eq!(shared.get(b"SM"), Some(&Object::Real(0.5)));
    let states = saved
        .page_ext_gstate_stroke_adjust_states(0)
        .expect("reads");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].stroke_adjust, Some(true));
    assert_eq!(states[0].smoothness, Some(0.25));

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_stroke_adjust(0, "GS", &entries(Some(false), None))
        .expect("updates");
    edit.set_page_ext_gstate_stroke_adjust(0, "GS2", &entries(Some(true), Some(1.0)))
        .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"SA"), Some(&Object::Boolean(false)));
    assert!(state.get(b"SM").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    let new_state = state_bytes(&saved, 0, "GS2").expect("new state");
    assert_eq!(new_state.get(b"SA"), Some(&Object::Boolean(true)));
    assert_eq!(new_state.get(b"SM"), Some(&Object::Real(1.0)));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_stroke_adjust(0, "GS")
        .expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert!(state.get(b"SA").is_none());
    assert!(state.get(b"SM").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // Clearing an entry-less state leaves it untouched, clearing again is fine.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_stroke_adjust(0, "GS")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS").is_some());
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_stroke_adjust(0, "GS2")
        .expect("clears only keys");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS2").is_none());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_stroke_adjust(0, "GS2", &entries(Some(true), Some(0.5)))
        .expect("restores state");
    edit.set_page_ext_gstate_stroke_adjust(0, "GS2", &entries(None, None))
        .expect("removes entries");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS2").expect("empty state");
    assert!(state.get(b"SA").is_none());
    assert!(state.get(b"SM").is_none());
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc.page_ext_gstate_stroke_adjust_states(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    for value in [-0.1, 1.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            edit.set_page_ext_gstate_stroke_adjust(0, "GS", &entries(Some(true), Some(value)))
                .is_err(),
            "{value}"
        );
    }
    assert!(
        edit.set_page_ext_gstate_stroke_adjust(1, "GS", &entries(Some(true), Some(0.5)))
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_stroke_adjust(0, "", &entries(Some(true), Some(0.5)))
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_stroke_adjust(0, &long_name, &entries(Some(true), Some(0.5)))
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_stroke_adjust(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_stroke_adjust(0, "").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved
        .page_ext_gstate_stroke_adjust_states(0)
        .expect("reads");
    assert_eq!(before, after);
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(state.get(b"SA").is_none());
    assert!(state.get(b"SM").is_none());

    let states = (0..=4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/ExtGState << {states} >>")));
    assert!(
        doc.page_ext_gstate_stroke_adjust_states(0)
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
        full.set_page_ext_gstate_stroke_adjust(0, "New", &entries(Some(true), Some(0.5)))
            .is_err()
    );
    full.set_page_ext_gstate_stroke_adjust(0, "G0", &entries(Some(true), Some(0.5)))
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "G0").expect("state");
    assert_eq!(state.get(b"SA"), Some(&Object::Boolean(true)));
    assert_eq!(state.get(b"SM"), Some(&Object::Real(0.5)));
}

#[test]
fn other_extgstate_authoring_validates_existing_sa_and_sm() {
    let malformed = [
        "/ExtGState << /GS << /SA 1 >> >>",
        "/ExtGState << /GS << /SM -0.5 >> >>",
        "/ExtGState << /GS << /SM 2 >> >>",
        "/ExtGState << /GS << /SM (smooth) >> >>",
    ];
    for resources in malformed {
        let doc = open(&one_page(resources));
        let before = state_bytes(&doc, 0, "GS");
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_ext_gstate_stroke_adjust(0, "GS", &entries(Some(true), Some(0.5)))
                .is_err(),
            "set SA/SM: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_stroke_adjust(0, "GS").is_err(),
            "clear SA/SM: {resources}"
        );
        assert!(
            edit.set_page_ext_gstate_print_state(
                0,
                "GS",
                &ExtGStatePrintEntries {
                    overprint_stroke: Some(true),
                    ..ExtGStatePrintEntries::default()
                }
            )
            .is_err(),
            "set print: {resources}"
        );
        assert!(
            edit.set_page_ext_gstate_black_point_compensation(
                0,
                "GS",
                &ExtGStateBlackPointEntries {
                    use_black_point_compensation: Some("ON".into()),
                }
            )
            .is_err(),
            "set black point: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(state_bytes(&saved, 0, "GS"), before, "{resources}");
    }

    let mut edit = MutableDocument::new(open(&one_page(
        "/ExtGState << /GS << /SA false /SM 0.25 /OP true >> >>",
    )));
    edit.set_page_ext_gstate_print_state(
        0,
        "GS",
        &ExtGStatePrintEntries {
            overprint_mode: Some(1),
            ..ExtGStatePrintEntries::default()
        },
    )
    .expect("updates valid state");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"SA"), Some(&Object::Boolean(false)));
    assert_eq!(state.get(b"SM"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OPM"), Some(&Object::Integer(1)));
}
