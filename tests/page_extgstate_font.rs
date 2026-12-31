//! Page `/Resources /ExtGState` `/Font [font size]` (§8.4.5 Table 57):
//! reading and authoring.

use pdf2::{
    Dictionary, Document, ExtGStateFontEntries, MutableDocument, Object, ObjectId,
    PageExtGStateFontState,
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

/// One page with object 4 as a valid font dictionary.
fn one_page_with_font(resources: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << {resources} >> >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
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

fn entries(font: Option<ObjectId>, font_size: Option<f64>) -> ExtGStateFontEntries {
    ExtGStateFontEntries { font, font_size }
}

#[test]
fn reads_indirect_font_fixture() {
    let bytes = include_bytes!("fixtures/extgstate-font-indirect.pdf");
    let doc = open(bytes);
    let states = doc.page_ext_gstate_font_states(0).expect("reads states");
    assert_eq!(states.len(), 1);
    let state = &states[0];
    let alias: &PageExtGStateFontState = state;
    assert_eq!(alias.name, "GS1");
    assert_eq!(alias.font, Some(ObjectId::new(5, 0)));
    assert_eq!(alias.font_size, Some(24.0));
}

#[test]
fn reads_values_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Font << /F1 6 0 R >> /ExtGState << \
         /Indirect << /Font [6 0 R 7 0 R] /CA 0.5 >> \
         /Chained << /Font [8 0 R 9 0 R] >> \
         /Direct << /Font [<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> 12] >> \
         /Null << /Font null >> /Absent << /CA 1 >> /NullState null >> >>"
            .into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        "24".into(),
        "6 0 R".into(),
        "0".into(),
    ]));
    let states = doc.page_ext_gstate_font_states(0).expect("reads states");
    assert_eq!(states.len(), 5);
    let find = |name: &str| {
        states
            .iter()
            .find(|state| state.name == name)
            .expect("named state")
    };
    assert_eq!(find("Indirect").font, Some(ObjectId::new(6, 0)));
    assert_eq!(find("Indirect").font_size, Some(24.0));
    assert_eq!(find("Chained").font, Some(ObjectId::new(8, 0)));
    assert_eq!(find("Chained").font_size, Some(0.0));
    assert_eq!(find("Direct").font, None);
    assert_eq!(find("Direct").font_size, Some(12.0));
    assert_eq!(find("Null").font, None);
    assert_eq!(find("Null").font_size, None);
    assert_eq!(find("Absent").font, None);
    assert_eq!(find("Absent").font_size, None);
    assert!(
        doc.page_ext_gstate_font_states(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn treats_null_as_absent_and_refuses_malformed_values() {
    let doc = open(&one_page(
        "/ExtGState << /Null << /Font null >> /NullState null >>",
    ));
    let states = doc.page_ext_gstate_font_states(0).expect("null");
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].font, None);
    assert_eq!(states[0].font_size, None);

    let bad = [
        "/ExtGState 42",
        "/ExtGState << /GS 42 >>",
        "/ExtGState << /GS << /Font 42 >> >>",
        "/ExtGState << /GS << /Font [] >> >>",
        "/ExtGState << /GS << /Font [<< /Type /Font >>] >> >>",
        "/ExtGState << /GS << /Font [<< /Type /Font >> 12 13] >> >>",
        "/ExtGState << /GS << /Font [42 12] >> >>",
        "/ExtGState << /GS << /Font [<< /Foo 1 >> 12] >> >>",
        "/ExtGState << /GS << /Font [<< /Type /Page >> 12] >> >>",
        "/ExtGState << /GS << /Font [<< /Subtype 1 >> 12] >> >>",
        "/ExtGState << /GS << /Font [<< /Type /Font >> -1] >> >>",
        "/ExtGState << /GS << /Font [<< /Type /Font >> true] >> >>",
        "/ExtGState << /GS << /Font [<< /Type /Font >> /12] >> >>",
        "/ExtGState << /GS << /Font [null 12] >> >>",
        "/ExtGState << /GS << /Font [<< /Type /Font >> null] >> >>",
        "/ExtGState << / << /Font [<< /Type /Font >> 12] >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_ext_gstate_font_states(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ExtGState << {long_name} << /Font [<< /Type /Font >> 12] >> >>"
        )))
        .page_ext_gstate_font_states(0)
        .is_err()
    );
    assert!(doc.page_ext_gstate_font_states(1).is_err());
}

#[test]
fn set_update_clear_preserves_other_keys_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Font << /F1 6 0 R >> /ExtGState << /GS << /CA 0.25 /OP true >> >> \
         /ColorSpace << >> >>"
            .into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ]));
    let font = ObjectId::new(6, 0);
    let mut edit = MutableDocument::new(doc);
    edit.set_page_ext_gstate_font(0, "GS", &entries(Some(font), Some(24.0)))
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("state");
    let array = state.get(b"Font").expect("/Font");
    let Object::Array(items) = array else {
        panic!("/Font must be an array");
    };
    assert_eq!(items.len(), 2);
    assert_eq!(items[0], Object::Reference(font));
    assert_eq!(items[1].as_real(), Some(24.0));
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // The second page still shares the untouched original resources.
    assert!(
        state_bytes(&saved, 1, "GS")
            .expect("shared state")
            .get(b"Font")
            .is_none()
    );

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_font(0, "GS", &entries(Some(font), Some(10.0)))
        .expect("updates");
    edit.set_page_ext_gstate_font(0, "GS2", &entries(Some(font), Some(8.0)))
        .expect("creates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let states = saved.page_ext_gstate_font_states(0).expect("reads");
    let find = |name: &str| states.iter().find(|s| s.name == name).expect("state");
    assert_eq!(find("GS").font, Some(font));
    assert_eq!(find("GS").font_size, Some(10.0));
    assert_eq!(find("GS2").font, Some(font));
    assert_eq!(find("GS2").font_size, Some(8.0));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_font(0, "GS").expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "GS").expect("preserved state");
    assert!(state.get(b"Font").is_none());
    assert_eq!(state.get(b"CA"), Some(&Object::Real(0.25)));
    assert_eq!(state.get(b"OP"), Some(&Object::Boolean(true)));
    // Clearing again is fine; clearing a key-only state removes it.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_font(0, "GS")
        .expect("idempotent");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS").is_some());
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_ext_gstate_font(0, "GS2")
        .expect("clears only key");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(state_bytes(&saved, 0, "GS2").is_none());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_ext_gstate_font(0, "GS", &entries(Some(font), Some(12.0)))
        .expect("restores state");
    edit.set_page_ext_gstate_font(0, "GS", &entries(None, None))
        .expect("removes entry");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(
        state_bytes(&saved, 0, "GS")
            .expect("state")
            .get(b"Font")
            .is_none()
    );
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page_with_font("/ExtGState << /GS << /CA 0.5 >> >>"));
    let before = doc.page_ext_gstate_font_states(0).expect("reads");
    let font = ObjectId::new(4, 0);
    let mut edit = MutableDocument::new(doc);
    assert!(
        edit.set_page_ext_gstate_font(1, "GS", &entries(Some(font), Some(12.0)))
            .is_err()
    );
    assert!(
        edit.set_page_ext_gstate_font(0, "", &entries(Some(font), Some(12.0)))
            .is_err()
    );
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_ext_gstate_font(0, &long_name, &entries(Some(font), Some(12.0)))
            .is_err()
    );
    assert!(edit.clear_page_ext_gstate_font(1, "GS").is_err());
    assert!(edit.clear_page_ext_gstate_font(0, "").is_err());
    for bad in [
        entries(Some(font), None),
        entries(None, Some(12.0)),
        entries(Some(font), Some(-1.0)),
        entries(Some(font), Some(f64::NAN)),
        entries(Some(font), Some(f64::INFINITY)),
        entries(Some(ObjectId::new(99, 0)), Some(12.0)),
    ] {
        assert!(
            edit.set_page_ext_gstate_font(0, "GS", &bad).is_err(),
            "{bad:?}"
        );
    }
    let saved = open(&edit.save_incremental().expect("saves"));
    let after = saved.page_ext_gstate_font_states(0).expect("reads");
    assert_eq!(before, after);
    assert_eq!(
        state_bytes(&saved, 0, "GS").expect("state").get(b"Font"),
        None
    );

    let bad_bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /ExtGState << /GS << /CA 0.5 >> >> >> >>"
            .into(),
        "42".into(),
        "<< /Foo 1 >>".into(),
        "<< /Type /Page >>".into(),
    ]);
    for id in [4, 5, 6] {
        let mut edit = MutableDocument::new(open(&bad_bytes));
        assert!(
            edit.set_page_ext_gstate_font(
                0,
                "GS",
                &entries(Some(ObjectId::new(id, 0)), Some(12.0))
            )
            .is_err(),
            "object {id} is not a font dictionary"
        );
    }

    for resources in [
        "/ExtGState 42",
        "/ExtGState << /GS << /Font 42 /CA 0.5 >> >>",
        "/ExtGState << /GS << /Font [42 12] /CA 0.5 >> >>",
        "/ExtGState << /GS << /CA 0.5 >> /Bad << /Font 42 >> >>",
    ] {
        let mut edit = MutableDocument::new(open(&one_page_with_font(resources)));
        assert!(
            edit.set_page_ext_gstate_font(0, "GS", &entries(Some(font), Some(12.0)))
                .is_err(),
            "{resources}"
        );
        assert!(
            edit.clear_page_ext_gstate_font(0, "GS").is_err(),
            "{resources}"
        );
    }
}

#[test]
fn enforces_entry_caps() {
    let states = (0..=4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/ExtGState << {states} >>")));
    assert!(
        doc.page_ext_gstate_font_states(0)
            .expect_err("4097 entries exceed the cap")
            .to_string()
            .contains("4096")
    );
    let states = (0..4096)
        .map(|i| format!("/G{i} << /CA 1 >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let font = ObjectId::new(4, 0);
    let mut full = MutableDocument::new(open(&one_page_with_font(&format!(
        "/ExtGState << {states} >>"
    ))));
    assert!(
        full.set_page_ext_gstate_font(0, "New", &entries(Some(font), Some(12.0)))
            .is_err()
    );
    full.set_page_ext_gstate_font(0, "G0", &entries(Some(font), Some(12.0)))
        .expect("existing name still accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let state = state_bytes(&saved, 0, "G0").expect("state");
    assert!(matches!(state.get(b"Font"), Some(Object::Array(items)) if items.len() == 2));

    let fields = (0..4096)
        .map(|i| format!("/X{i} 1"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut edit = MutableDocument::new(open(&one_page_with_font(&format!(
        "/ExtGState << /GS << {fields} >> >>"
    ))));
    assert!(
        edit.set_page_ext_gstate_font(0, "GS", &entries(Some(font), Some(12.0)))
            .is_err()
    );
}
