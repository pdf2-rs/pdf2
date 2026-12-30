//! AcroForm field `/TI` tab order index reading and authoring (§12.7.3.1).

use pdf2::{Document, MutableDocument, Object};

fn pdf(objects: &[&str]) -> Vec<u8> {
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

#[test]
fn tab_indexes_read_absent_null_inherited_and_indirect_values() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 8 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /T (Parent) /FT /Ch /TI 9 0 R /Kids [5 0 R 6 0 R] >>",
        "<< /T (Inherited) /Kids [] >>",
        "<< /T (Own) /TI 2 /Kids [] >>",
        "<< /T (Absent) /FT /Tx >>",
        "<< /Fields [4 0 R 7 0 R] >>",
        "9",
    ]))
    .expect("opens");
    assert_eq!(
        document.form_field_tab_indexes().expect("tab indexes"),
        vec![Some(9), Some(2), None],
        "indirect and inherited /TI resolve, absent is None, in document order"
    );
    assert_eq!(
        document.form_field_names().expect("names"),
        vec!["Parent.Inherited", "Parent.Own", "Absent"]
    );
}

#[test]
fn tab_indexes_read_inherited_override_and_skip_null() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 8 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /T (Parent) /FT /Ch /TI 9 /Kids [5 0 R 6 0 R 7 0 R] >>",
        "<< /T (Inherited) /Kids [] >>",
        "<< /T (Own) /TI 2 /Kids [] >>",
        "<< /T (Nulled) /TI null /Kids [] >>",
        "<< /Fields [4 0 R] >>",
    ]))
    .expect("opens");
    assert_eq!(
        document.form_field_tab_indexes().expect("tab indexes"),
        vec![Some(9), Some(2), Some(9)]
    );
}

#[test]
fn malformed_tab_indexes_are_refused() {
    for bad in ["-1", "/Name", "(1)", "1.5"] {
        let field = format!("<< /T (A) /FT /Tx /TI {bad} >>");
        let document = Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Fields [4 0 R] >>",
            &field,
        ]))
        .expect("opens");
        assert!(
            document.form_field_tab_indexes().is_err(),
            "an /AcroForm field with /TI {bad} must be refused"
        );
    }
}

#[test]
fn set_field_tab_index_writes_updates_clears_and_preserves_keys() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Annot /Subtype /Widget /FT /Ch /T (Choice) /Rect [0 0 100 20] /TU (Pick one) /TI 4 /Custom (keep) >>",
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_field_tab_index("Choice", Some(11))
        .expect("update");
    let updated = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        updated.form_field_tab_indexes().expect("indexes"),
        vec![Some(11)]
    );
    let metadata = updated.form_field_metadata().expect("metadata");
    assert_eq!(metadata[0].tooltip.as_deref(), Some("Pick one"));
    assert_eq!(metadata[0].name, "Choice");
    let field = pdf2::field(&updated, "Choice")
        .expect("lookup")
        .expect("field");
    let dict = field.dict(&updated).expect("dict");
    assert_eq!(dict.get(b"TI"), Some(&Object::Integer(11)));
    assert!(matches!(
        dict.get(b"Custom"),
        Some(Object::String(value)) if value.as_bytes() == b"keep"
    ));

    let mut edit = MutableDocument::new(updated);
    edit.set_field_tab_index("Choice", None).expect("clear");
    let cleared = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        cleared.form_field_tab_indexes().expect("indexes"),
        vec![None]
    );
    let field = pdf2::field(&cleared, "Choice")
        .expect("lookup")
        .expect("field");
    let dict = field.dict(&cleared).expect("dict");
    assert!(!dict.contains_key(b"TI"));
    assert!(matches!(
        dict.get(b"Custom"),
        Some(Object::String(value)) if value.as_bytes() == b"keep"
    ));
}

#[test]
fn set_field_tab_index_refuses_missing_fields_and_negatives_atomically() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [0 0 100 20] /TI 2 >>",
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    assert!(edit.set_field_tab_index("Missing", Some(1)).is_err());
    assert!(edit.set_field_tab_index("Name", Some(-1)).is_err());
    let saved = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        saved.form_field_tab_indexes().expect("indexes"),
        vec![Some(2)],
        "failed edits leave the field untouched"
    );
}
