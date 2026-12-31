//! Page `/Resources /ExtGState` `/BG`, `/BG2`, `/UCR` and `/UCR2`
//! black-generation and undercolour-removal functions (§8.4.5 Table 57):
//! reading and authoring.

use pdf2::{
    Dictionary, Document, Error, ExtGStateColorFunction, ExtGStateColorFunctionEntries,
    MutableDocument, Object, Stream,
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

fn function_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("FunctionType", Object::Integer(2));
    dict.insert(
        "Domain",
        Object::array([Object::Integer(0), Object::Integer(1)]),
    );
    dict.insert("C0", Object::array([Object::Integer(0)]));
    dict.insert("C1", Object::array([Object::Integer(1)]));
    dict.insert("N", Object::Integer(1));
    dict
}

fn function_stream() -> Stream {
    let mut dict = function_dict();
    dict.insert("Length", Object::Integer(4));
    Stream::new(dict, b"ABCD".to_vec())
}

fn entries(
    bg: Option<Vec<ExtGStateColorFunction>>,
    bg2: Option<Vec<ExtGStateColorFunction>>,
    ucr: Option<ExtGStateColorFunction>,
    ucr2: Option<ExtGStateColorFunction>,
) -> ExtGStateColorFunctionEntries {
    ExtGStateColorFunctionEntries {
        black_generation: bg,
        black_generation_2: bg2,
        undercolor_removal: ucr,
        undercolor_removal_2: ucr2,
    }
}

#[test]
fn reads_values_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState << /Bg 9 0 R /NullState << /BG null /BG2 null /UCR null /UCR2 null >> \
         /Absent << /CA 0.5 >> >> /ColorSpace << >> >>"
            .into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".into(),
        "<< /FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] /BitsPerSample 8 /Length 2 >>\n\
         stream\nAB\nendstream"
            .into(),
        "<< /BG [6 0 R 7 0 R] /BG2 /Default /UCR 7 0 R /UCR2 8 0 R /CA 0.5 >>".into(),
    ]));
    let states = doc
        .page_ext_gstate_color_function_states(0)
        .expect("reads states");
    assert_eq!(states.len(), 3);
    let find = |name: &str| {
        states
            .iter()
            .find(|state| state.name == name)
            .expect("named state")
    };
    let bg = find("Bg");
    let black = bg.black_generation.as_ref().expect("BG");
    assert_eq!(black.len(), 2);
    assert!(matches!(
        &black[0],
        ExtGStateColorFunction::Dictionary(dict)
            if dict.get(b"FunctionType") == Some(&Object::Integer(2))
    ));
    assert!(matches!(&black[1], ExtGStateColorFunction::Dictionary(_)));
    assert_eq!(
        bg.black_generation_2,
        Some(vec![ExtGStateColorFunction::Name("Default".into())])
    );
    assert!(matches!(
        &bg.undercolor_removal,
        Some(ExtGStateColorFunction::Dictionary(dict))
            if dict.get(b"Domain")
                == Some(&Object::array([Object::Integer(0), Object::Integer(1)]))
    ));
    match &bg.undercolor_removal_2 {
        Some(ExtGStateColorFunction::Stream(stream)) => assert_eq!(stream.data(), b"AB"),
        other => panic!("expected stream, got {other:?}"),
    }
    let null = find("NullState");
    assert_eq!(null.black_generation, None);
    assert_eq!(null.black_generation_2, None);
    assert_eq!(null.undercolor_removal, None);
    assert_eq!(null.undercolor_removal_2, None);
    let absent = find("Absent");
    assert_eq!(absent.black_generation, None);
    assert_eq!(absent.black_generation_2, None);
    assert_eq!(absent.undercolor_removal, None);
    assert_eq!(absent.undercolor_removal_2, None);
    assert!(
        doc.page_ext_gstate_color_function_states(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn reads_inherited_resources_and_refuses_malformed_shapes() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 \
         /Resources << /ExtGState << /Inh << /BG 5 0 R /UCR2 /Default >> >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 6 0 R >>".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".into(),
        "<< /ExtGState null >>".into(),
    ]));
    let states = doc
        .page_ext_gstate_color_function_states(0)
        .expect("inherited");
    assert_eq!(states.len(), 1);
    let black = states[0].black_generation.as_ref().expect("BG");
    assert_eq!(black.len(), 1);
    assert!(matches!(&black[0], ExtGStateColorFunction::Dictionary(_)));
    assert_eq!(
        states[0].undercolor_removal_2,
        Some(ExtGStateColorFunction::Name("Default".into()))
    );
    assert!(
        doc.page_ext_gstate_color_function_states(1)
            .expect("null map")
            .is_empty()
    );

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /BG 42 >> >>",
        "/ExtGState << /GS << /BG (function) >> >>",
        "/ExtGState << /GS << /BG [] >> >>",
        "/ExtGState << /GS << /BG [42] >> >>",
        "/ExtGState << /GS << /BG << /Domain 5 >> >> >>",
        "/ExtGState << /GS << /BG << /Domain [0 1 /x] >> >> >>",
        "/ExtGState << /GS << /BG << /FunctionType 9 >> >> >>",
        "/ExtGState << /GS << /BG2 << /FunctionType 2 /Domain [0 1] /N 0 >> >> >>",
        "/ExtGState << /GS << /BG2 << /FunctionType 2 /Domain [0 1] /N (bad) >> >> >>",
        "/ExtGState << /GS << /UCR 42 >> >>",
        "/ExtGState << /GS << /UCR [ /Default ] >> >>",
        "/ExtGState << /GS << /UCR2 true >> >>",
        "/ExtGState << / << /UCR /Default >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_color_function_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << /GS << /UCR {long_name} >> >>"
        )))
        .page_ext_gstate_color_function_states(0)
        .is_err()
    );
    let mut huge = String::from("<<");
    for index in 0..4097 {
        huge.push_str(&format!(" /K{index} 0"));
    }
    huge.push_str(" >>");
    assert!(
        open(&one_page(&format!("/ExtGState << /GS << /BG {huge} >> >>")))
            .page_ext_gstate_color_function_states(0)
            .is_err()
    );
}

#[test]
fn set_update_clear_preserves_other_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState << /GS << /CA 0.25 /OP true /SM 0.5 >> /Other << /SA true >> >> \
         /ColorSpace << >> >>"
            .into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    let setting = entries(
        Some(vec![
            ExtGStateColorFunction::Dictionary(function_dict()),
            ExtGStateColorFunction::Name("Default".into()),
        ]),
        Some(vec![ExtGStateColorFunction::Name("Default".into())]),
        Some(ExtGStateColorFunction::Dictionary(function_dict())),
        Some(ExtGStateColorFunction::Stream(function_stream())),
    );
    edit.set_page_ext_gstate_color_functions(0, "GS", &setting)
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(matches!(state.get(b"BG"), Some(Object::Array(items)) if items.len() == 2));
    assert_eq!(state.get(b"BG2"), Some(&Object::Name(b"Default".to_vec())));
    assert!(matches!(state.get(b"UCR"), Some(Object::Dictionary(_))));
    let stream_id = match state.get(b"UCR2") {
        Some(Object::Reference(id)) => *id,
        other => panic!("expected stream reference, got {other:?}"),
    };
    let stream = saved.get_object(stream_id).expect("stream object");
    assert_eq!(stream.as_stream().expect("stream").data(), b"ABCD");
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    assert_eq!(state.get(b"SM"), Some(&Object::Real(0.5)));
    // The second page still shares the untouched original resources.
    let shared = state_bytes(&saved, 1, "GS").expect("shared state");
    assert!(shared.get(b"BG").is_none());
    assert!(shared.get(b"UCR2").is_none());
    assert_eq!(shared.get(b"SM"), Some(&Object::Real(0.5)));
    let states = saved
        .page_ext_gstate_color_function_states(0)
        .expect("reads");
    assert_eq!(states.len(), 2);
    assert_eq!(states[0].name, "GS");
    assert_eq!(states[1].name, "Other");
    assert_eq!(states[0].black_generation.as_ref().map(Vec::len), Some(2));
    assert_eq!(
        states[0].black_generation_2,
        Some(vec![ExtGStateColorFunction::Name("Default".into())])
    );
    assert!(matches!(
        states[0].undercolor_removal,
        Some(ExtGStateColorFunction::Dictionary(_))
    ));
    assert!(matches!(
        states[0].undercolor_removal_2,
        Some(ExtGStateColorFunction::Stream(_))
    ));

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_color_functions(
        0,
        "GS",
        &entries(
            None,
            Some(vec![ExtGStateColorFunction::Name("Identity".into())]),
            None,
            None,
        ),
    )
    .expect("updates");
    edit.set_page_ext_gstate_color_functions(
        0,
        "GS2",
        &entries(
            Some(vec![ExtGStateColorFunction::Name("Default".into())]),
            None,
            None,
            None,
        ),
    )
    .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(state.get(b"BG").is_none());
    assert_eq!(state.get(b"BG2"), Some(&Object::Name(b"Identity".to_vec())));
    assert!(state.get(b"UCR").is_none());
    assert!(state.get(b"UCR2").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    let new_state = state_bytes(&saved, 0, "GS2").expect("new state");
    assert_eq!(
        new_state.get(b"BG"),
        Some(&Object::Name(b"Default".to_vec()))
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_color_functions(0, "GS")
        .expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert!(state.get(b"BG2").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    // Clearing again is idempotent, and a state with only the colour keys is removed.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_color_functions(0, "GS")
        .expect("idempotent");
    edit.clear_page_ext_gstate_color_functions(0, "GS2")
        .expect("clears only keys");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS").is_some());
    assert!(state_bytes(&saved, 0, "GS2").is_none());
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc.page_ext_gstate_color_function_states(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    let valid = entries(
        Some(vec![ExtGStateColorFunction::Name("Default".into())]),
        None,
        None,
        None,
    );
    let mut bad_domain = function_dict();
    bad_domain.insert(
        "Domain",
        Object::array([Object::Real(f64::NAN), Object::Integer(1)]),
    );
    let mut zero_n = function_dict();
    zero_n.insert("N", Object::Integer(0));
    let mut bad_type = function_dict();
    bad_type.insert("FunctionType", Object::Integer(9));
    let too_many = {
        let mut dict = Dictionary::new();
        for index in 0..4097 {
            dict.insert(format!("K{index}"), Object::Integer(0));
        }
        dict
    };
    let ucr = |function: ExtGStateColorFunction| ExtGStateColorFunctionEntries {
        undercolor_removal: Some(function),
        ..ExtGStateColorFunctionEntries::default()
    };
    let invalid = [
        entries(Some(vec![]), None, None, None),
        ucr(ExtGStateColorFunction::Name(String::new())),
        ucr(ExtGStateColorFunction::Name("a\0b".into())),
        ucr(ExtGStateColorFunction::Dictionary(bad_domain)),
        ucr(ExtGStateColorFunction::Dictionary(zero_n)),
        ucr(ExtGStateColorFunction::Dictionary(bad_type)),
        ucr(ExtGStateColorFunction::Dictionary(too_many)),
        entries(
            Some(vec![ExtGStateColorFunction::Name("x".repeat(4097))]),
            None,
            None,
            None,
        ),
    ];
    for value in &invalid {
        assert!(
            edit.set_page_ext_gstate_color_functions(0, "GS", value)
                .is_err()
        );
    }
    assert!(
        edit.set_page_ext_gstate_color_functions(1, "GS", &valid)
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_color_functions(0, "", &valid)
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_color_functions(0, &long_name, &valid)
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_color_functions(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_color_functions(0, "").is_err());
    assert!(edit.changes().is_empty());
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved
        .page_ext_gstate_color_function_states(0)
        .expect("reads");
    assert_eq!(before, after);
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert!(state.get(b"BG").is_none());

    let states = (0..=4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/ExtGState << {states} >>")));
    let error = doc
        .page_ext_gstate_color_function_states(0)
        .expect_err("4097 entries exceed the cap");
    assert!(matches!(error, Error::TooMany { .. }));
    let states = (0..4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut full = MutableDocument::new(open(&one_page(&format!("/ExtGState << {states} >>"))));
    assert!(
        full.set_page_ext_gstate_color_functions(0, "New", &valid)
            .is_err()
    );
    full.set_page_ext_gstate_color_functions(0, "G0", &valid)
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "G0").expect("state");
    assert_eq!(state.get(b"BG"), Some(&Object::Name(b"Default".to_vec())));
}

#[test]
fn authoring_validates_existing_color_functions() {
    let malformed = [
        "/ExtGState << /GS << /BG 42 >> >>",
        "/ExtGState << /GS << /BG [] >> >>",
        "/ExtGState << /GS << /BG2 << /Domain [0 1] /N 0 >> >> >>",
        "/ExtGState << /GS << /UCR [ /Default ] >> >>",
        "/ExtGState << /GS << /UCR2 << /Domain [0 1 /x] >> >> >>",
        "/ExtGState << /GS << /CA 0.5 >> /Other << /BG << /FunctionType 9 >> >> >>",
    ];
    let setting = entries(
        Some(vec![ExtGStateColorFunction::Name("Default".into())]),
        None,
        None,
        None,
    );
    for resources in malformed {
        let doc = open(&one_page(resources));
        let before = state_bytes(&doc, 0, "GS");
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_ext_gstate_color_functions(0, "GS", &setting)
                .is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_color_functions(0, "GS").is_err(),
            "clear: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(state_bytes(&saved, 0, "GS"), before, "{resources}");
    }
}
