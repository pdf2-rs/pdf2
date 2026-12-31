//! `/Fields` requirements for `/Action /Include` and `/Action /Exclude` in
//! AcroForm field `/Lock` dictionaries (§12.7.3 Table 233).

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
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        field.into(),
    ])
}

fn lock_of(document: &Document, name: &str) -> pdf2::Dictionary {
    let field = pdf2::field(document, name).expect("lookup").expect("field");
    let dict = field.dict(document).expect("dict");
    let Some(Object::Dictionary(lock)) = dict.get(b"Lock") else {
        panic!("expected a /Lock dictionary");
    };
    lock.clone()
}

#[test]
fn rejects_include_and_exclude_without_nonempty_fields() {
    for lock in [
        "<< /Action /Include >>",
        "<< /Action /Include /Fields [] >>",
        "<< /Action /Include /Fields null >>",
        "<< /Action /Exclude >>",
        "<< /Action /Exclude /Fields [] >>",
        "<< /Action /Exclude /Fields null >>",
    ] {
        let field = format!("<< /T (Sig) /FT /Sig /Lock {lock} >>");
        let document = Document::open(field_pdf(&field)).expect("opens");
        assert!(
            matches!(
                document.form_field_lock("Sig"),
                Err(Error::Malformed { .. })
            ),
            "a field /Lock {lock} must be refused"
        );
    }

    for fields in ["", " /Fields []"] {
        let field = format!("<< /T (Sig) /FT /Sig /Lock << /Action /All{fields} >> >>");
        let document = Document::open(field_pdf(&field)).expect("opens");
        assert_eq!(
            document.form_field_lock("Sig").expect("lock"),
            Some(FormFieldLock {
                action: "All".into(),
                fields: Vec::new(),
                permissions: None,
            }),
            "an /Action /All /Lock with absent or empty /Fields stays valid"
        );
    }
}

#[test]
fn writes_and_reads_include_and_exclude_fields_round_trip() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig) /Rect [0 0 100 20] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    for (action, names, permissions) in [
        ("Include", vec!["A", "B"], Some(3)),
        ("Exclude", vec!["C"], None),
    ] {
        let expected = FormFieldLock {
            action: action.into(),
            fields: names.iter().map(|name| (*name).into()).collect(),
            permissions,
        };
        edit.set_form_field_lock("Sig", Some(&expected))
            .expect("set");
        let saved = Document::open(edit.save_incremental().expect("save")).expect("reopens");
        assert_eq!(saved.form_field_lock("Sig").expect("lock"), Some(expected));
        let lock = lock_of(&saved, "Sig");
        let Some(Object::Array(items)) = lock.get(b"Fields") else {
            panic!("expected /Fields on /Action /{action}");
        };
        assert_eq!(
            items.as_slice(),
            names
                .iter()
                .map(|name| Object::String(pdf2::PdfString::from(*name)))
                .collect::<Vec<_>>()
        );
        edit = MutableDocument::new(saved);
    }
}

#[test]
fn all_keeps_fields_absent_when_empty() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig) /Rect [0 0 100 20] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_form_field_lock(
        "Sig",
        Some(&FormFieldLock {
            action: "Include".into(),
            fields: vec!["A".into()],
            permissions: None,
        }),
    )
    .expect("set include");
    edit.set_form_field_lock(
        "Sig",
        Some(&FormFieldLock {
            action: "All".into(),
            fields: Vec::new(),
            permissions: None,
        }),
    )
    .expect("set all");
    let saved = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    let lock = lock_of(&saved, "Sig");
    assert!(!lock.contains_key(b"Fields"));
    assert_eq!(
        saved.form_field_lock("Sig").expect("lock"),
        Some(FormFieldLock {
            action: "All".into(),
            fields: Vec::new(),
            permissions: None,
        })
    );
}

#[test]
fn rejects_empty_include_or_exclude_before_mutating() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig) /Rect [0 0 100 20] /Lock << /Action /All >> >>"
            .into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    for action in ["Include", "Exclude"] {
        assert!(matches!(
            edit.set_form_field_lock(
                "Sig",
                Some(&FormFieldLock {
                    action: action.into(),
                    fields: Vec::new(),
                    permissions: None,
                }),
            ),
            Err(Error::Malformed { .. })
        ));
    }
    let saved = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        saved.form_field_lock("Sig").expect("lock"),
        Some(FormFieldLock {
            action: "All".into(),
            fields: Vec::new(),
            permissions: None,
        })
    );
}
