//! Page `/Resources /ExtGState` print and colour-state entries
//! (§8.4.2 Table 58): reading, detection and authoring.

use pdf2::{
    Dictionary, Document, ExtGStatePrintEntries, ExtGStatePrintState, MutableDocument, Object,
    ObjectId, PageExtGStatePrintState,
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

fn two_pages(page0: &str, page1: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] {page0} >>"),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] {page1} >>"),
    ])
}

fn find<'a>(states: &'a [ExtGStatePrintState], name: &str) -> &'a ExtGStatePrintState {
    states
        .iter()
        .find(|state| state.name == name)
        .expect("named state")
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

#[test]
fn reads_all_seven_entries_and_resolves_indirect_values() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState 6 0 R >>".into(),
        "<< /GS1 7 0 R /GS2 << /OP false /op false /OPM 3 \
         /RI /AbsoluteColorimetric /TR << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
         /TR2 13 0 R /HT 11 0 R >> >>".into(),
        "<< /OP 9 0 R /op true /OPM 8 0 R /RI 12 0 R /TR /Identity /TR2 10 0 R /HT /Default /CA 0.5 >>"
            .into(),
        "1".into(),
        "true".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".into(),
        "<< /HalftoneType 1 /Frequency 60 /Angle 45 /SpotFunction /Round /Length 0 >>\nstream\n\nendstream"
            .into(),
        "/Perceptual".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 /Length 0 >>\nstream\n\nendstream"
            .into(),
    ]));
    let states = doc.page_ext_gstate_print_states(0).expect("reads states");
    assert_eq!(states.len(), 2);
    let gs1 = find(&states, "GS1");
    assert_eq!(gs1.overprint_stroke, Some(true));
    assert_eq!(gs1.overprint_fill, Some(true));
    assert_eq!(gs1.overprint_mode, Some(1));
    assert_eq!(gs1.rendering_intent.as_deref(), Some("Perceptual"));
    assert!(gs1.has_transfer && gs1.has_transfer2 && gs1.has_halftone);
    let gs2 = find(&states, "GS2");
    assert_eq!(gs2.overprint_stroke, Some(false));
    assert_eq!(gs2.overprint_fill, Some(false));
    assert_eq!(gs2.overprint_mode, Some(3));
    assert_eq!(
        gs2.rendering_intent.as_deref(),
        Some("AbsoluteColorimetric")
    );
    assert!(gs2.has_transfer && gs2.has_transfer2 && gs2.has_halftone);
    assert!(
        doc.page_ext_gstate_print_states(1)
            .expect("absent")
            .is_empty()
    );
    let alias: &PageExtGStatePrintState = gs1;
    assert_eq!(alias.name, "GS1");
}

#[test]
fn reads_inherited_resources_and_treats_null_as_absent() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 \
         /Resources << /ExtGState << /GS << /OP null /op null /OPM null /RI null \
         /TR null /TR2 null /HT null >> /NullState null >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState null >>".into(),
    ]));
    let states = doc.page_ext_gstate_print_states(0).expect("inherited");
    assert_eq!(states.len(), 1);
    let gs = find(&states, "GS");
    assert_eq!(gs.overprint_stroke, None);
    assert_eq!(gs.overprint_fill, None);
    assert_eq!(gs.overprint_mode, None);
    assert_eq!(gs.rendering_intent, None);
    assert!(!gs.has_transfer && !gs.has_transfer2 && !gs.has_halftone);
    assert!(
        doc.page_ext_gstate_print_states(1)
            .expect("null map")
            .is_empty()
    );
}

#[test]
fn read_refuses_malformed_entries_and_bounds() {
    let bad_resources = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /OP 1 >> >>",
        "/ExtGState << /GS << /op (yes) >> >>",
        "/ExtGState << /GS << /OPM 4 >> >>",
        "/ExtGState << /GS << /OPM -1 >> >>",
        "/ExtGState << /GS << /OPM 1.0 >> >>",
        "/ExtGState << /GS << /OPM (1) >> >>",
        "/ExtGState << /GS << /RI /Draft >> >>",
        "/ExtGState << /GS << /RI 42 >> >>",
        "/ExtGState << /GS << /TR 42 >> >>",
        "/ExtGState << /GS << /TR [] >> >>",
        "/ExtGState << /GS << /TR2 42 >> >>",
        "/ExtGState << /GS << /HT 42 >> >>",
        "/ExtGState << / << /OP true >> >>",
    ];
    for resources in bad_resources {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_print_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /OP true >> >>"
        )))
        .page_ext_gstate_print_states(0)
        .is_err()
    );
    let entries = (0..=4096)
        .map(|index| format!("/G{index} << >>"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!("/ExtGState << {entries} >>")))
            .page_ext_gstate_print_states(0)
            .is_err()
    );
    let state_entries = (0..=4096)
        .map(|index| format!("/K{index} {index}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!(
            "/ExtGState << /GS << {state_entries} >> >>"
        )))
        .page_ext_gstate_print_states(0)
        .is_err()
    );
    let cyclic = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /ExtGState 4 0 R >> >>"
            .into(),
        "<< /GS 5 0 R >>".into(),
        "6 0 R".into(),
        "5 0 R".into(),
    ]);
    assert!(open(&cyclic).page_ext_gstate_print_states(0).is_err());
    assert!(
        open(&one_page(""))
            .page_ext_gstate_print_states(3)
            .unwrap_err()
            .to_string()
            .contains("page index")
    );
}

fn entries(
    stroke: Option<bool>,
    fill: Option<bool>,
    mode: Option<i64>,
    intent: Option<&str>,
) -> ExtGStatePrintEntries {
    ExtGStatePrintEntries {
        overprint_stroke: stroke,
        overprint_fill: fill,
        overprint_mode: mode,
        rendering_intent: intent.map(str::to_owned),
    }
}

#[test]
fn authoring_set_update_clear_preserves_unrelated_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Custom (keep) \
         /Resources 5 0 R >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Font << /F1 8 0 R >> /ExtGState 6 0 R >>".into(),
        "<< /GS 7 0 R /Keep << /OP true >> >>".into(),
        "<< /OP false /CA 0.5 /TR /Identity /HT /Default >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_print_state(
        0,
        "GS",
        &entries(Some(true), Some(false), Some(2), Some("Perceptual")),
    )
    .expect("sets state");
    let saved = open(&edit.save_incremental().expect("saves"));
    let states = saved.page_ext_gstate_print_states(0).expect("reads");
    let gs = find(&states, "GS");
    assert_eq!(gs.overprint_stroke, Some(true));
    assert_eq!(gs.overprint_fill, Some(false));
    assert_eq!(gs.overprint_mode, Some(2));
    assert_eq!(gs.rendering_intent.as_deref(), Some("Perceptual"));
    assert!(gs.has_transfer && gs.has_halftone && !gs.has_transfer2);
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));
    assert_eq!(state.get(b"TR"), Some(&Object::Name(b"Identity".to_vec())));
    assert_eq!(state.get(b"HT"), Some(&Object::Name(b"Default".to_vec())));
    assert_eq!(find(&states, "Keep").overprint_stroke, Some(true));
    // Page 1 shared the same indirect resources and is unchanged.
    let other = saved.page_ext_gstate_print_states(1).expect("reads page 1");
    let original = find(&other, "GS");
    assert_eq!(original.overprint_stroke, Some(false));
    assert_eq!(original.overprint_fill, None);
    assert_eq!(original.overprint_mode, None);
    assert_eq!(original.rendering_intent, None);
    assert!(original.has_transfer && original.has_halftone);
    let base_state = saved.get_object(ObjectId::new(7, 0)).expect("base state");
    let base_dict = base_state.as_dict().expect("dictionary");
    assert_eq!(base_dict.get(b"OP"), Some(&Object::Boolean(false)));
    assert_eq!(base_dict.get(b"CA"), Some(&Object::Real(0.5)));
    assert!(base_dict.get(b"OPM").is_none());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_print_state(0, "GS", &entries(None, None, Some(3), None))
        .expect("updates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let gs = find(&saved.page_ext_gstate_print_states(0).expect("reads"), "GS").clone();
    assert_eq!(gs.overprint_stroke, None);
    assert_eq!(gs.overprint_fill, None);
    assert_eq!(gs.overprint_mode, Some(3));
    assert_eq!(gs.rendering_intent, None);
    assert!(gs.has_transfer && gs.has_halftone);
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_print_state(0, "GS")
        .expect("clears");
    edit.set_page_ext_gstate_print_state(0, "New", &entries(None, None, None, None))
        .expect("creates empty state");
    let saved = open(&edit.save_incremental().expect("saves"));
    let states = saved.page_ext_gstate_print_states(0).expect("reads");
    let gs = find(&states, "GS");
    assert_eq!(gs.overprint_stroke, None);
    assert_eq!(gs.overprint_mode, None);
    assert!(gs.has_transfer && gs.has_halftone);
    assert!(states.iter().any(|state| state.name == "New"));
    let page = saved.page(0).expect("page");
    let page_dict = saved
        .get_object(page.id.expect("indirect"))
        .expect("page object");
    assert_eq!(
        page_dict
            .as_dict()
            .and_then(|dict| dict.get(b"Custom"))
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".into())
    );
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"Font").is_some());
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_print_state(0, "New")
        .expect("clears empty state");
    edit.clear_page_ext_gstate_print_state(0, "New")
        .expect("clear absent is a no-op");
    let saved = open(&edit.save_incremental().expect("saves"));
    let states = saved.page_ext_gstate_print_states(0).expect("reads");
    assert!(!states.iter().any(|state| state.name == "New"));
    assert!(
        saved
            .page_ext_gstate_print_states(1)
            .expect("page 1")
            .iter()
            .any(|state| {
                state.name == "GS" && state.overprint_stroke == Some(false) && state.has_transfer
            })
    );
}

#[test]
fn authoring_creates_resources_on_pages_without_them_and_refuses_atomically() {
    let doc = open(&two_pages("", ""));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_print_state(
        0,
        "GS",
        &entries(Some(true), Some(true), Some(1), Some("Saturation")),
    )
    .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state created");
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    assert_eq!(
        state.get(b"RI"),
        Some(&Object::Name(b"Saturation".to_vec()))
    );
    assert!(
        saved
            .page_ext_gstate_print_states(1)
            .expect("page 1")
            .is_empty()
    );

    let bad_names = [String::new(), "x".repeat(4097)];
    let good = entries(Some(true), None, None, None);
    let bad_entries = [
        entries(None, None, Some(-1), None),
        entries(None, None, Some(4), None),
        entries(None, None, None, Some("Draft")),
    ];
    let mut edit = MutableDocument::new(open(&two_pages(
        "/Resources << /ExtGState << /GS << /OP true >> >> >>",
        "",
    )));
    for name in &bad_names {
        assert!(
            edit.set_page_ext_gstate_print_state(0, name, &good)
                .is_err()
        );
        assert!(edit.clear_page_ext_gstate_print_state(0, name).is_err());
    }
    for entries in &bad_entries {
        assert!(
            edit.set_page_ext_gstate_print_state(0, "GS", entries)
                .is_err()
        );
    }
    assert!(
        edit.set_page_ext_gstate_print_state(2, "GS", &good)
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_print_state(2, "GS").is_err());
    assert!(edit.changes().is_empty());

    let malformed = [
        "/Resources << /ExtGState 42 >>",
        "/Resources << /ExtGState << /GS 42 >> >>",
        "/Resources 42",
    ];
    for page in malformed {
        let mut edit = MutableDocument::new(open(&two_pages(page, "")));
        assert!(
            edit.set_page_ext_gstate_print_state(0, "GS", &good)
                .is_err()
        );
        assert!(edit.clear_page_ext_gstate_print_state(0, "GS").is_err());
        assert!(edit.changes().is_empty(), "{page}");
    }
    let direct = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [<< /Type /Page /MediaBox [0 0 300 300] >>] /Count 1 >>".into(),
    ]);
    let mut edit = MutableDocument::new(open(&direct));
    assert!(
        edit.set_page_ext_gstate_print_state(0, "GS", &good)
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_print_state(0, "GS").is_err());
    assert!(edit.changes().is_empty());
}

#[test]
fn authoring_inherited_resources_materializes_page_local_resources() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 \
         /Resources << /ExtGState << /GS << /OP true /TR /Identity >> >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.clear_page_ext_gstate_print_state(0, "GS")
        .expect("clears inherited print entry");
    let saved = open(&edit.save_incremental().expect("saves"));
    let page0 = saved.page_ext_gstate_print_states(0).expect("page 0");
    let gs = find(&page0, "GS");
    assert_eq!(gs.overprint_stroke, None);
    assert!(gs.has_transfer);
    let page1 = saved.page_ext_gstate_print_states(1).expect("page 1");
    assert_eq!(find(&page1, "GS").overprint_stroke, Some(true));
}
