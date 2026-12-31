//! Authoring validation and atomic refusal for `/ExtGState` `/SMask`.

use super::*;

#[test]
fn authoring_validates_and_refuses_atomically() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                /Resources << /ExtGState << /GS << /CA 0.5 >> >> >> >>";
    let build = || {
        open(&pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            page.into(),
            FORM.into(),
            FUNCTION.into(),
        ]))
    };
    let doc = build();
    let before = doc.page_ext_gstate_soft_mask_states(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    for backdrop in [
        vec![],
        vec![0.5, 0.5],
        vec![0.0, 0.0, 0.0, 0.0, 0.0],
        vec![f64::NAN],
        vec![f64::INFINITY],
        vec![0.0, f64::NEG_INFINITY, 0.0],
    ] {
        assert!(
            edit.set_page_ext_gstate_soft_mask(
                0,
                "GS",
                &entries(Some(spec(
                    ExtGStateSoftMaskKind::Alpha,
                    4,
                    Some(backdrop),
                    None
                )))
            )
            .is_err()
        );
    }
    for group in [1, 5, 99] {
        assert!(
            edit.set_page_ext_gstate_soft_mask(
                0,
                "GS",
                &entries(Some(spec(ExtGStateSoftMaskKind::Alpha, group, None, None)))
            )
            .is_err(),
            "group {group}"
        );
    }
    for function in [1, 3, 4, 99] {
        assert!(
            edit.set_page_ext_gstate_soft_mask(
                0,
                "GS",
                &entries(Some(spec(
                    ExtGStateSoftMaskKind::Alpha,
                    4,
                    None,
                    Some(ExtGStateSoftMaskTransfer::Function(ObjectId::new(
                        function, 0
                    )))
                )))
            )
            .is_err(),
            "function {function}"
        );
    }
    assert!(
        edit.set_page_ext_gstate_soft_mask(
            1,
            "GS",
            &entries(Some(spec(ExtGStateSoftMaskKind::Alpha, 4, None, None)))
        )
        .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_soft_mask(
            0,
            "",
            &entries(Some(spec(ExtGStateSoftMaskKind::Alpha, 4, None, None)))
        )
        .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_soft_mask(
            0,
            &long_name,
            &entries(Some(spec(ExtGStateSoftMaskKind::Alpha, 4, None, None)))
        )
        .is_err()
    );
    assert!(edit.clear_page_ext_gstate_soft_mask(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_soft_mask(0, "").is_err());
    assert!(edit.changes().is_empty());
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.page_ext_gstate_soft_mask_states(0).expect("reads"),
        before
    );

    let malformed = [
        "/ExtGState << /GS << /SMask /Other >> >>",
        "/ExtGState << /GS << /SA 1 >> >>",
        "/ExtGState << /Bad << /SMask /Other >> /GS << /CA 0.5 >> >>",
    ];
    for resources in malformed {
        let doc = open(&pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                 /Resources << {resources} >> >>"
            ),
            FORM.into(),
        ]));
        let before = state_bytes(&doc, 0, "GS");
        let mut edit = MutableDocument::new(doc);
        let valid = entries(Some(spec(
            ExtGStateSoftMaskKind::Alpha,
            4,
            None,
            Some(ExtGStateSoftMaskTransfer::Identity),
        )));
        assert!(
            edit.set_page_ext_gstate_soft_mask(0, "GS", &valid).is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_soft_mask(0, "GS").is_err(),
            "clear: {resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_soft_mask(0, "Bad").is_err(),
            "{resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(state_bytes(&saved, 0, "GS"), before, "{resources}");
    }

    let states = (0..4096)
        .map(|index| format!("/G{index} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << /ExtGState << {states} >> >> >>"
        ),
        FORM.into(),
    ]));
    let mut full = MutableDocument::new(doc);
    let valid = entries(Some(spec(ExtGStateSoftMaskKind::Luminosity, 4, None, None)));
    assert!(
        full.set_page_ext_gstate_soft_mask(0, "New", &valid)
            .is_err()
    );
    full.set_page_ext_gstate_soft_mask(0, "G0", &valid)
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "G0").expect("state");
    assert!(state.get(b"SMask").is_some());
}
