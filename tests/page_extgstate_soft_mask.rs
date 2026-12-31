//! Page `/Resources /ExtGState` `/SMask` soft-mask entry (§8.4.5 Table 57,
//! §11.6.5.1 Table 143): reading and authoring.

use pdf2::{
    Dictionary, Document, ExtGStateSoftMask, ExtGStateSoftMaskDictionary, ExtGStateSoftMaskEntries,
    ExtGStateSoftMaskKind, ExtGStateSoftMaskSetting, ExtGStateSoftMaskSpec,
    ExtGStateSoftMaskTransfer, ExtGStateStrokeAdjustEntries, MutableDocument, Object, ObjectId,
    PageExtGStateSoftMaskState, PdfString,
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

const FORM: &str =
    "<< /Length 0 /Type /XObject /Subtype /Form /BBox [0 0 10 10] >>\nstream\n\nendstream";
const FUNCTION: &str = "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>";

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

fn with_form(resources: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << {resources} >> >>"
        ),
        FORM.into(),
        "<< /Length 0 /Type /XObject /Subtype /Image /Width 1 /Height 1 >>\nstream\n\nendstream"
            .into(),
        "42".into(),
        FUNCTION.into(),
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

fn find<'a>(
    states: &'a [pdf2::ExtGStateSoftMaskState],
    name: &str,
) -> &'a PageExtGStateSoftMaskState {
    states
        .iter()
        .find(|state| state.name == name)
        .expect("named state")
}

fn mask_dict(
    kind: ExtGStateSoftMaskKind,
    group: u32,
    backdrop: Option<Vec<f64>>,
    has_transfer: bool,
) -> ExtGStateSoftMask {
    ExtGStateSoftMask::Dictionary(ExtGStateSoftMaskDictionary {
        kind,
        group: Some(ObjectId::new(group, 0)),
        backdrop,
        has_transfer,
    })
}

fn entries(soft_mask: Option<ExtGStateSoftMaskSetting>) -> ExtGStateSoftMaskEntries {
    ExtGStateSoftMaskEntries { soft_mask }
}

fn spec(
    kind: ExtGStateSoftMaskKind,
    group: u32,
    backdrop: Option<Vec<f64>>,
    transfer: Option<ExtGStateSoftMaskTransfer>,
) -> ExtGStateSoftMaskSetting {
    ExtGStateSoftMaskSetting::Dictionary(ExtGStateSoftMaskSpec {
        kind,
        group: ObjectId::new(group, 0),
        backdrop,
        transfer,
    })
}

#[test]
fn reads_none_dictionary_entries_and_resolves_indirect_values() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ExtGState 6 0 R >>".into(),
        "<< /NoneState << /SMask /None /CA 0.5 >> /Lum 7 0 R \
         /Alpha << /SMask << /S /Alpha /G 8 0 R /BC 9 0 R /TR 10 0 R >> >> \
         /Absent << /CA 1 >> /Null << /SMask null >> /NullState null >>"
            .into(),
        "<< /SMask << /Type /SoftMask /S /Luminosity /G 8 0 R \
         /BC [0.25 0.5 0.75] /TR /Identity >> >>"
            .into(),
        FORM.into(),
        "[0.5]".into(),
        FUNCTION.into(),
    ]));
    let states = doc.page_ext_gstate_soft_mask_states(0).expect("reads");
    assert_eq!(states.len(), 5);
    assert_eq!(
        find(&states, "NoneState").soft_mask,
        Some(ExtGStateSoftMask::None)
    );
    assert_eq!(
        find(&states, "Lum").soft_mask,
        Some(mask_dict(
            ExtGStateSoftMaskKind::Luminosity,
            8,
            Some(vec![0.25, 0.5, 0.75]),
            true
        ))
    );
    assert_eq!(
        find(&states, "Alpha").soft_mask,
        Some(mask_dict(
            ExtGStateSoftMaskKind::Alpha,
            8,
            Some(vec![0.5]),
            true
        ))
    );
    assert_eq!(find(&states, "Absent").soft_mask, None);
    assert_eq!(find(&states, "Null").soft_mask, None);
    let alias: &PageExtGStateSoftMaskState = find(&states, "Lum");
    assert_eq!(alias.name, "Lum");
    assert!(
        doc.page_ext_gstate_soft_mask_states(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 4 0 R >>".into(),
        "<< /ExtGState << /GS << /SMask << /Type null /S /Luminosity /G 5 0 R \
         /BC null /TR null >> >> >> >>"
            .into(),
        FORM.into(),
    ]));
    let states = doc.page_ext_gstate_soft_mask_states(0).expect("nulls");
    assert_eq!(states.len(), 1);
    assert_eq!(
        states[0].soft_mask,
        Some(mask_dict(ExtGStateSoftMaskKind::Luminosity, 5, None, false))
    );

    let huge = format!("{}.0", "9".repeat(400));
    let bad = [
        "/ExtGState 42".to_owned(),
        "/ExtGState << /GS 42 >>".to_owned(),
        "/ExtGState << /GS << /SMask /Other >> >>".to_owned(),
        "/ExtGState << /GS << /SMask 42 >> >>".to_owned(),
        "/ExtGState << /GS << /SMask [] >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /G 4 0 R >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Bogus /G 4 0 R >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S 42 /G 4 0 R >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G null >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 6 0 R >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 5 0 R >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /Type /Bogus /S /Alpha /G 4 0 R >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /BC 1 >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /BC [] >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /BC [0 0] >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /BC [0 0 0 0 0] >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /BC [0 (x) 0] >> >>".to_owned(),
        format!("/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /BC [0 0 {huge}] >> >> >>"),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /TR /Other >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /TR 42 >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /TR << /X 1 >> >> >>".to_owned(),
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /TR << /FunctionType 9 >> >> >>"
            .to_owned(),
        "/ExtGState << / << /SMask /None >> >>".to_owned(),
    ];
    for resources in &bad {
        assert!(
            open(&with_form(resources))
                .page_ext_gstate_soft_mask_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&with_form(&format!(
            "/ExtGState << {long_name} << /SMask /None >> >>"
        )))
        .page_ext_gstate_soft_mask_states(0)
        .is_err()
    );
    let padding = (0..=4096)
        .map(|index| format!("/K{index} 0"))
        .collect::<Vec<_>>()
        .join(" ");
    let too_many = format!("/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R {padding} >> >> >>");
    assert!(
        open(&with_form(&too_many))
            .page_ext_gstate_soft_mask_states(0)
            .expect_err("nested mask cap")
            .to_string()
            .contains("4096")
    );
    let too_many = format!(
        "/ExtGState << /GS << /SMask << /S /Alpha /G 4 0 R /TR << /FunctionType 2 {padding} >> >> >> >>"
    );
    assert!(
        open(&with_form(&too_many))
            .page_ext_gstate_soft_mask_states(0)
            .expect_err("nested function cap")
            .to_string()
            .contains("4096")
    );
    assert!(
        open(&one_page(""))
            .page_ext_gstate_soft_mask_states(2)
            .unwrap_err()
            .to_string()
            .contains("page index")
    );
}

#[test]
fn set_update_clear_preserves_unrelated_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Custom (keep) \
         /Resources 5 0 R >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ExtGState << /GS << /CA 0.25 /OP true >> \
         /Existing << /SMask << /Type /SoftMask /S /Luminosity /G 6 0 R /Custom 42 >> \
         /CA 0.5 >> /Keep << /OP true >> >> /ColorSpace << >> >>"
            .into(),
        FORM.into(),
        FUNCTION.into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_soft_mask(
        0,
        "GS",
        &entries(Some(spec(
            ExtGStateSoftMaskKind::Luminosity,
            6,
            Some(vec![0.5]),
            Some(ExtGStateSoftMaskTransfer::Identity),
        ))),
    )
    .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    let mask = state.get(b"SMask").expect("mask");
    let mask = mask.as_dict().expect("mask dictionary");
    assert_eq!(mask.get(b"Type"), Some(&Object::Name(b"SoftMask".to_vec())));
    assert_eq!(mask.get(b"S"), Some(&Object::Name(b"Luminosity".to_vec())));
    assert_eq!(
        mask.get(b"G"),
        Some(&Object::Reference(ObjectId::new(6, 0)))
    );
    assert_eq!(
        mask.get(b"BC"),
        Some(&Object::Array(vec![Object::Real(0.5)]))
    );
    assert_eq!(mask.get(b"TR"), Some(&Object::Name(b"Identity".to_vec())));
    // Page 1 shares the original resources and is untouched.
    let other = state_bytes(&saved, 1, "GS").expect("shared state");
    assert!(other.get(b"SMask").is_none());
    assert_eq!(other.get(b"CA"), Some(&Object::Real(0.25)));
    let states = saved.page_ext_gstate_soft_mask_states(0).expect("reads");
    assert_eq!(
        find(&states, "GS").soft_mask,
        Some(mask_dict(
            ExtGStateSoftMaskKind::Luminosity,
            6,
            Some(vec![0.5]),
            true
        ))
    );
    assert_eq!(
        find(&states, "Existing").soft_mask,
        Some(mask_dict(ExtGStateSoftMaskKind::Luminosity, 6, None, false))
    );

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_soft_mask(
        0,
        "Existing",
        &entries(Some(spec(
            ExtGStateSoftMaskKind::Alpha,
            6,
            None,
            Some(ExtGStateSoftMaskTransfer::Function(ObjectId::new(7, 0))),
        ))),
    )
    .expect("updates preserving custom mask key");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "Existing").expect("state");
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));
    let mask = state.get(b"SMask").and_then(Object::as_dict).expect("mask");
    assert_eq!(mask.get(b"Custom"), Some(&Object::Integer(42)));
    assert_eq!(mask.get(b"S"), Some(&Object::Name(b"Alpha".to_vec())));
    assert!(mask.get(b"BC").is_none());
    assert_eq!(
        mask.get(b"TR"),
        Some(&Object::Reference(ObjectId::new(7, 0)))
    );
    assert_eq!(
        saved
            .page_ext_gstate_soft_mask_states(0)
            .expect("reads")
            .iter()
            .find(|state| state.name == "Existing")
            .unwrap()
            .soft_mask,
        Some(mask_dict(ExtGStateSoftMaskKind::Alpha, 6, None, true))
    );

    // Other ExtGState authoring preserves the soft-mask entry.
    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_stroke_adjust(
        0,
        "Existing",
        &ExtGStateStrokeAdjustEntries {
            stroke_adjust: Some(true),
            smoothness: None,
        },
    )
    .expect("sets SA");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "Existing").expect("state");
    assert_eq!(state.get(b"SA"), Some(&Object::Boolean(true)));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));
    assert!(state.get(b"SMask").is_some());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_soft_mask(0, "GS2", &entries(Some(ExtGStateSoftMaskSetting::None)))
        .expect("writes /None");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS2").expect("state");
    assert_eq!(state.get(b"SMask"), Some(&Object::Name(b"None".to_vec())));
    let states = saved.page_ext_gstate_soft_mask_states(0).expect("reads");
    assert_eq!(
        find(&states, "GS2").soft_mask,
        Some(ExtGStateSoftMask::None)
    );

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_soft_mask(0, "GS", &entries(None))
        .expect("removes entry");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state preserved");
    assert!(state.get(b"SMask").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_soft_mask(0, "GS")
        .expect("clear absent is a no-op");
    edit.clear_page_ext_gstate_soft_mask(0, "GS2")
        .expect("clears only key");
    edit.clear_page_ext_gstate_soft_mask(0, "Existing")
        .expect("clears Existing mask");
    edit.clear_page_ext_gstate_soft_mask(0, "Absent")
        .expect("clear missing state is a no-op");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS2").is_none());
    let state = state_bytes(&saved, 0, "Existing").expect("state");
    assert!(state.get(b"SMask").is_none());
    assert_eq!(state.get(b"SA"), Some(&Object::Boolean(true)));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.5)));
    assert!(state_bytes(&saved, 0, "Keep").is_some());

    let page = saved.page(0).expect("page");
    let page_dict = saved.get_object(page.id.expect("indirect")).expect("page");
    assert_eq!(
        page_dict
            .as_dict()
            .and_then(|dict| dict.get(b"Custom"))
            .and_then(Object::as_string)
            .map(PdfString::text_value),
        Some("keep".into())
    );
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"ColorSpace").is_some());
}

#[path = "page_extgstate_soft_mask/authoring.rs"]
mod authoring;
