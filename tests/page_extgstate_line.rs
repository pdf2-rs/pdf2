//! Page `/Resources /ExtGState` `/LW`, `/LC`, `/LJ`, `/ML` and `/D` line
//! state (§8.4.5 Table 57): reading, validation and authoring.

use pdf2::{
    Dictionary, Document, Error, ExtGStateLineEntries, ExtGStateLineState, MutableDocument, Object,
    PageExtGStateLineState,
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

fn entries() -> ExtGStateLineEntries {
    ExtGStateLineEntries::default()
}

fn find<'a>(states: &'a [ExtGStateLineState], name: &str) -> &'a ExtGStateLineState {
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
        "<< /Direct << /LW 2.5 /LC 1 /LJ 2 /ML 4 /D [[3 1] 0.5] /CA 0.5 >> \
         /Indirect 7 0 R /DashArray << /D [13 0 R 14 0 R] >> \
         /Null << /LW null /LC null /LJ null /ML null /D null >> \
         /Absent << /CA 1 >> /NullState null >>"
            .into(),
        "<< /LW 8 0 R /LC 9 0 R /LJ 10 0 R /ML 11 0 R /D 12 0 R >>".into(),
        "2".into(),
        "0".into(),
        "1".into(),
        "10".into(),
        "[[1.5 2.5] 0.25]".into(),
        "[2 1]".into(),
        "0.75".into(),
    ]));
    let states = doc.page_ext_gstate_line_states(0).expect("reads states");
    assert_eq!(states.len(), 5);
    let direct = find(&states, "Direct");
    assert_eq!(direct.line_width, Some(2.5));
    assert_eq!(direct.line_cap, Some(1));
    assert_eq!(direct.line_join, Some(2));
    assert_eq!(direct.miter_limit, Some(4.0));
    assert_eq!(direct.dash_array, Some(vec![3.0, 1.0]));
    assert_eq!(direct.dash_phase, Some(0.5));
    let indirect = find(&states, "Indirect");
    assert_eq!(indirect.line_width, Some(2.0));
    assert_eq!(indirect.line_cap, Some(0));
    assert_eq!(indirect.line_join, Some(1));
    assert_eq!(indirect.miter_limit, Some(10.0));
    assert_eq!(indirect.dash_array, Some(vec![1.5, 2.5]));
    assert_eq!(indirect.dash_phase, Some(0.25));
    let dash_array = find(&states, "DashArray");
    assert_eq!(dash_array.dash_array, Some(vec![2.0, 1.0]));
    assert_eq!(dash_array.dash_phase, Some(0.75));
    let null = find(&states, "Null");
    assert_eq!(null.line_width, None);
    assert_eq!(null.dash_array, None);
    assert_eq!(null.dash_phase, None);
    let absent = find(&states, "Absent");
    assert_eq!(absent.line_width, None);
    assert_eq!(absent.dash_array, None);
    let alias: &PageExtGStateLineState = direct;
    assert_eq!(alias.name, "Direct");
    assert!(
        doc.page_ext_gstate_line_states(1)
            .expect("missing resources")
            .is_empty()
    );
    assert!(doc.page_ext_gstate_line_states(2).is_err());
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&one_page(
        "/ExtGState << /Null << /D null /LW null >> /NullState null >>",
    ));
    let states = doc.page_ext_gstate_line_states(0).expect("null");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].dash_array, None);
    assert_eq!(states[0].dash_phase, None);
    assert_eq!(states[0].line_width, None);

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /LW -1 >> >>",
        "/ExtGState << /GS << /LW (1) >> >>",
        "/ExtGState << /GS << /LW /1 >> >>",
        "/ExtGState << /GS << /LW true >> >>",
        "/ExtGState << /GS << /LC 3 >> >>",
        "/ExtGState << /GS << /LC -1 >> >>",
        "/ExtGState << /GS << /LC (1) >> >>",
        "/ExtGState << /GS << /LJ 3 >> >>",
        "/ExtGState << /GS << /LJ -1 >> >>",
        "/ExtGState << /GS << /LJ 1.0 >> >>",
        "/ExtGState << /GS << /ML 0.5 >> >>",
        "/ExtGState << /GS << /ML -1 >> >>",
        "/ExtGState << /GS << /ML (10) >> >>",
        "/ExtGState << /GS << /D 5 >> >>",
        "/ExtGState << /GS << /D [] >> >>",
        "/ExtGState << /GS << /D [[1 2]] >> >>",
        "/ExtGState << /GS << /D [[1 2] 0 3] >> >>",
        "/ExtGState << /GS << /D [5 0] >> >>",
        "/ExtGState << /GS << /D [null 0] >> >>",
        "/ExtGState << /GS << /D [[1 (bad)] 0] >> >>",
        "/ExtGState << /GS << /D [[1 -1] 0] >> >>",
        "/ExtGState << /GS << /D [[1 2] -1] >> >>",
        "/ExtGState << /GS << /D [[1 2] null] >> >>",
        "/ExtGState << / << /LW 1 >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_line_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /LW 1 >> >>"
        )))
        .page_ext_gstate_line_states(0)
        .is_err()
    );
    assert!(doc.page_ext_gstate_line_states(1).is_err());
}

#[test]
fn oversized_dash_arrays_are_refused_before_entries_resolve() {
    let entries = "1 ".repeat(4097);
    let direct = open(&one_page(&format!(
        "/ExtGState << /GS << /D [[{entries}] 0] >> >>"
    )));
    assert!(
        matches!(
            direct.page_ext_gstate_line_states(0),
            Err(Error::TooMany {
                what: "an /ExtGState /D dash array",
                limit: 4096
            })
        ),
        "direct dash array"
    );
    let referenced = "99 0 R ".repeat(4097);
    let direct_refs = open(&one_page(&format!(
        "/ExtGState << /GS << /D [[{referenced}] 0] >> >>"
    )));
    assert!(
        matches!(
            direct_refs.page_ext_gstate_line_states(0),
            Err(Error::TooMany {
                what: "an /ExtGState /D dash array",
                limit: 4096
            })
        ),
        "oversized direct dash array must be refused before resolving entries"
    );
    let indirect = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /ExtGState << /GS << /D [4 0 R 0] >> >> >> >>"
            .into(),
        format!("[{referenced}]"),
    ]));
    assert!(
        matches!(
            indirect.page_ext_gstate_line_states(0),
            Err(Error::TooMany {
                what: "an /ExtGState /D dash array",
                limit: 4096
            })
        ),
        "indirect dash array"
    );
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
    edit.set_page_ext_gstate_line_state(
        0,
        "GS",
        &ExtGStateLineEntries {
            line_width: Some(2.5),
            line_cap: Some(1),
            line_join: Some(2),
            miter_limit: Some(4.0),
            dash_array: Some(vec![3.0, 1.5]),
            dash_phase: Some(0.5),
        },
    )
    .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"LW"), Some(&Object::Real(2.5)));
    assert_eq!(state.get(b"LC"), Some(&Object::Integer(1)));
    assert_eq!(state.get(b"LJ"), Some(&Object::Integer(2)));
    assert_eq!(state.get(b"ML"), Some(&Object::Real(4.0)));
    assert_eq!(
        state.get(b"D"),
        Some(&Object::Array(vec![
            Object::Array(vec![Object::Real(3.0), Object::Real(1.5)]),
            Object::Real(0.5),
        ]))
    );
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    let shared = state_bytes(&saved, 1, "GS").expect("shared state");
    assert!(shared.get(b"LW").is_none());
    assert_eq!(shared.get(b"SM"), Some(&Object::Real(0.5)));
    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_line_state(
        0,
        "GS",
        &ExtGStateLineEntries {
            line_width: Some(1.0),
            ..entries()
        },
    )
    .expect("updates");
    edit.set_page_ext_gstate_line_state(
        0,
        "GS2",
        &ExtGStateLineEntries {
            dash_array: Some(vec![5.0]),
            ..entries()
        },
    )
    .expect("creates dash array only");
    edit.set_page_ext_gstate_line_state(
        0,
        "GS3",
        &ExtGStateLineEntries {
            dash_phase: Some(2.0),
            ..entries()
        },
    )
    .expect("creates dash phase only");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"LW"), Some(&Object::Real(1.0)));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    let states = saved.page_ext_gstate_line_states(0).expect("reads");
    let gs2 = find(&states, "GS2");
    assert_eq!(gs2.dash_array, Some(vec![5.0]));
    assert_eq!(gs2.dash_phase, Some(0.0));
    let gs3 = find(&states, "GS3");
    assert_eq!(gs3.dash_array, Some(vec![]));
    assert_eq!(gs3.dash_phase, Some(2.0));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_line_state(0, "GS")
        .expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert!(state.get(b"LW").is_none());
    assert!(state.get(b"D").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_line_state(0, "GS")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS").is_some());
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_line_state(0, "GS2")
        .expect("removes key-less state");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS2").is_none());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_line_state(
        0,
        "GS2",
        &ExtGStateLineEntries {
            line_width: Some(1.0),
            line_cap: Some(0),
            ..entries()
        },
    )
    .expect("restores state");
    edit.set_page_ext_gstate_line_state(0, "GS2", &entries())
        .expect("removes entries");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS2").expect("empty state");
    assert!(state.get(b"LW").is_none());
    assert!(state.get(b"LC").is_none());
    assert!(state.get(b"D").is_none());
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc.page_ext_gstate_line_states(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    for value in [-0.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut bad = entries();
        bad.line_width = Some(value);
        assert!(
            edit.set_page_ext_gstate_line_state(0, "GS", &bad).is_err(),
            "LW {value}"
        );
        let mut bad = entries();
        bad.dash_phase = Some(value);
        assert!(
            edit.set_page_ext_gstate_line_state(0, "GS", &bad).is_err(),
            "D phase {value}"
        );
    }
    for value in [0.5, 0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut bad = entries();
        bad.miter_limit = Some(value);
        assert!(
            edit.set_page_ext_gstate_line_state(0, "GS", &bad).is_err(),
            "ML {value}"
        );
    }
    for value in [-1, 3] {
        let mut bad = entries();
        bad.line_cap = Some(value);
        assert!(
            edit.set_page_ext_gstate_line_state(0, "GS", &bad).is_err(),
            "LC {value}"
        );
        let mut bad = entries();
        bad.line_join = Some(value);
        assert!(
            edit.set_page_ext_gstate_line_state(0, "GS", &bad).is_err(),
            "LJ {value}"
        );
    }
    for array in [vec![-1.0], vec![f64::NAN], vec![0.0; 4097]] {
        let mut bad = entries();
        bad.dash_array = Some(array.clone());
        assert!(
            edit.set_page_ext_gstate_line_state(0, "GS", &bad).is_err(),
            "D array {array:?}"
        );
    }
    assert!(
        edit.set_page_ext_gstate_line_state(1, "GS", &entries())
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_line_state(0, "", &entries())
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_line_state(0, &long_name, &entries())
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_line_state(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_line_state(0, "").is_err());
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved.page_ext_gstate_line_states(0).expect("reads");
    assert_eq!(before, after);
    let state = state_bytes(&saved, 0, "GS").expect("state");
    for key in [b"LW".as_slice(), b"LC", b"LJ", b"ML", b"D"] {
        assert!(state.get(key).is_none());
    }
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));

    let states = (0..=4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/ExtGState << {states} >>")));
    assert!(
        doc.page_ext_gstate_line_states(0)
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
        full.set_page_ext_gstate_line_state(0, "New", &entries())
            .is_err()
    );
    full.set_page_ext_gstate_line_state(
        0,
        "G0",
        &ExtGStateLineEntries {
            line_width: Some(1.5),
            ..entries()
        },
    )
    .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "G0").expect("state");
    assert_eq!(state.get(b"LW"), Some(&Object::Real(1.5)));
}

#[test]
fn line_authoring_refuses_malformed_existing_line_entries() {
    let malformed = [
        "/ExtGState << /GS << /LW -1 >> >>",
        "/ExtGState << /GS << /LC 3 >> >>",
        "/ExtGState << /GS << /LJ (miter) >> >>",
        "/ExtGState << /GS << /ML 0.5 >> >>",
        "/ExtGState << /GS << /D [5 0] >> >>",
        "/ExtGState << /GS << /D [[1 -1] 0] >> >>",
        "/ExtGState << /GS << /D [[1 2] -1] >> >>",
    ];
    for resources in malformed {
        let doc = open(&one_page(resources));
        let before = state_bytes(&doc, 0, "GS");
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_ext_gstate_line_state(0, "GS", &entries())
                .is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_line_state(0, "GS").is_err(),
            "clear: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(state_bytes(&saved, 0, "GS"), before, "{resources}");
    }
}
