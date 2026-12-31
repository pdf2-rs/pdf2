//! AcroForm field `/Lock` signature field lock dictionary reading and
//! authoring (§12.7.3 Table 220, Table 233).

use pdf2::{Document, Error, FormFieldLock, MutableDocument, Object};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn field_pdf(field: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Fields [4 0 R] >>".into(),
        field.into(),
    ])
}

#[test]
fn reads_present_null_and_absent_field_locks() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Ignored 1 >>".into(),
        "<< /Fields [5 0 R 6 0 R 7 0 R 8 0 R] >>".into(),
        "<< /T (All) /FT /Sig /Lock << /Type /Lock /Action /All >> >>".into(),
        "<< /T (Include) /FT /Sig /Lock << /Action /Include /Fields [(A) (B)] /P 3 >> >>".into(),
        "<< /T (Absent) /FT /Sig >>".into(),
        "<< /T (Nulled) /FT /Sig /Lock null >>".into(),
    ]))
    .expect("opens");
    assert_eq!(
        document.form_field_locks().expect("locks"),
        vec![
            Some(FormFieldLock {
                action: "All".into(),
                fields: Vec::new(),
                permissions: None,
            }),
            Some(FormFieldLock {
                action: "Include".into(),
                fields: vec!["A".into(), "B".into()],
                permissions: Some(3),
            }),
            None,
            None,
        ]
    );
    assert_eq!(
        document.form_field_lock("Include").expect("lock"),
        Some(FormFieldLock {
            action: "Include".into(),
            fields: vec!["A".into(), "B".into()],
            permissions: Some(3),
        })
    );
    assert_eq!(document.form_field_lock("Nulled").expect("lock"), None);
    assert!(matches!(
        document.form_field_lock("Missing"),
        Err(Error::Form { .. })
    ));
}

#[test]
fn resolves_indirect_lock_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Ignored 1 >>".into(),
        "<< /Fields [5 0 R] >>".into(),
        "<< /T (Sig) /FT /Sig /Lock 6 0 R >>".into(),
        "<< /Type /Lock /Action 7 0 R /Fields 8 0 R /P 9 0 R >>".into(),
        "/Include".into(),
        "[10 0 R (B)]".into(),
        "7".into(),
        "(A)".into(),
    ]))
    .expect("opens");
    assert_eq!(
        document.form_field_locks().expect("locks"),
        vec![Some(FormFieldLock {
            action: "Include".into(),
            fields: vec!["A".into(), "B".into()],
            permissions: Some(7),
        })]
    );
}

#[test]
fn refuses_malformed_lock_dictionaries() {
    for lock in [
        "(not-a-dict)",
        "[]",
        "<< /Type /Wrong /Action /All >>",
        "<< /Type (Lock) /Action /All >>",
        "<< /Type /Lock >>",
        "<< /Action /Bogus >>",
        "<< /Action (All) >>",
        "<< /Action /All /Fields (A) >>",
        "<< /Action /All /Fields [(A) 1] >>",
        "<< /Action /All /P /Four >>",
    ] {
        let field = format!("<< /T (Sig) /FT /Sig /Lock {lock} >>");
        let document = Document::open(field_pdf(&field)).expect("opens");
        assert!(
            document.form_field_locks().is_err(),
            "a field /Lock {lock} must be refused"
        );
        assert!(
            document.form_field_lock("Sig").is_err(),
            "a field /Lock {lock} must be refused through lookup"
        );
    }
}

#[test]
fn refuses_lock_caps_and_oversized_entries() {
    let mut fields = String::from("[");
    for index in 0..4097 {
        if index > 0 {
            fields.push(' ');
        }
        fields.push_str("(F)");
    }
    fields.push(']');
    let field = format!("<< /T (Sig) /FT /Sig /Lock << /Action /All /Fields {fields} >> >>");
    let document = Document::open(field_pdf(&field)).expect("opens");
    assert!(matches!(
        document.form_field_locks(),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_name = "a".repeat(4097);
    let field = format!("<< /T (Sig) /FT /Sig /Lock << /Action /All /Fields [({long_name})] >> >>");
    let document = Document::open(field_pdf(&field)).expect("opens");
    assert!(matches!(
        document.form_field_locks(),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut entries = String::from("<< /Action /All");
    for index in 0..4096 {
        entries.push_str(&format!(" /K{index} 0"));
    }
    entries.push_str(" >>");
    let field = format!("<< /T (Sig) /FT /Sig /Lock {entries} >>");
    let document = Document::open(field_pdf(&field)).expect("opens");
    assert!(matches!(
        document.form_field_locks(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}

#[test]
fn sets_updates_and_clears_lock_preserving_unrelated_keys() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig) /Rect [0 0 100 20] /Custom (keep) >>"
            .into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_form_field_lock(
        "Sig",
        Some(&FormFieldLock {
            action: "Include".into(),
            fields: vec!["A".into(), "B".into()],
            permissions: Some(12),
        }),
    )
    .expect("set");
    let updated = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        updated.form_field_lock("Sig").expect("lock"),
        Some(FormFieldLock {
            action: "Include".into(),
            fields: vec!["A".into(), "B".into()],
            permissions: Some(12),
        })
    );
    let field = pdf2::field(&updated, "Sig")
        .expect("lookup")
        .expect("field");
    let dict = field.dict(&updated).expect("dict");
    assert!(matches!(dict.get(b"Lock"), Some(Object::Dictionary(_))));
    assert!(matches!(
        dict.get(b"Custom"),
        Some(Object::String(value)) if value.as_bytes() == b"keep"
    ));

    let mut edit = MutableDocument::new(updated);
    edit.clear_form_field_lock("Sig").expect("clear");
    let cleared = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(cleared.form_field_lock("Sig").expect("lock"), None);
    let field = pdf2::field(&cleared, "Sig")
        .expect("lookup")
        .expect("field");
    let dict = field.dict(&cleared).expect("dict");
    assert!(!dict.contains_key(b"Lock"));
    assert!(matches!(
        dict.get(b"Custom"),
        Some(Object::String(value)) if value.as_bytes() == b"keep"
    ));

    let mut edit = MutableDocument::new(cleared);
    edit.set_form_field_lock(
        "Sig",
        Some(&FormFieldLock {
            action: "All".into(),
            fields: Vec::new(),
            permissions: None,
        }),
    )
    .expect("set all");
    let all = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        all.form_field_lock("Sig").expect("lock"),
        Some(FormFieldLock {
            action: "All".into(),
            fields: Vec::new(),
            permissions: None,
        })
    );
    let field = pdf2::field(&all, "Sig").expect("lookup").expect("field");
    let dict = field.dict(&all).expect("dict");
    let Some(Object::Dictionary(lock)) = dict.get(b"Lock") else {
        panic!("expected a /Lock dictionary");
    };
    assert!(!lock.contains_key(b"Fields"));
    assert!(!lock.contains_key(b"P"));
    assert_eq!(lock.get(b"Action"), Some(&Object::name("All")));
}

#[test]
fn set_field_lock_validates_before_mutating() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R 4 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /FT /Sig /T (Sig) /Lock << /Action /All >> /Custom (keep) >>".into(),
        "<< /FT /Tx /T (Text) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let include = FormFieldLock {
        action: "Include".into(),
        fields: vec!["A".into()],
        permissions: Some(1),
    };
    assert!(edit.set_form_field_lock("Missing", Some(&include)).is_err());
    assert!(edit.clear_form_field_lock("Missing").is_err());
    assert!(
        edit.set_form_field_lock(
            "Sig",
            Some(&FormFieldLock {
                action: "Some".into(),
                fields: Vec::new(),
                permissions: None,
            }),
        )
        .is_err()
    );
    let mut too_many = include.clone();
    too_many.fields = (0..4097).map(|index| format!("F{index}")).collect();
    assert!(matches!(
        edit.set_form_field_lock("Sig", Some(&too_many)),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(
        edit.set_form_field_lock(
            "Sig",
            Some(&FormFieldLock {
                action: "All".into(),
                fields: vec!["a".repeat(4097)],
                permissions: None,
            }),
        )
        .is_err()
    );
    let saved = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        saved.form_field_lock("Sig").expect("lock"),
        Some(FormFieldLock {
            action: "All".into(),
            fields: Vec::new(),
            permissions: None,
        })
    );
    assert_eq!(saved.form_field_lock("Text").expect("lock"), None);
    let field = pdf2::field(&saved, "Sig").expect("lookup").expect("field");
    let dict = field.dict(&saved).expect("dict");
    assert!(matches!(
        dict.get(b"Custom"),
        Some(Object::String(value)) if value.as_bytes() == b"keep"
    ));
}
