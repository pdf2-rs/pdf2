#[test]
fn form_field_flags_match_fields() {
    let document = pdf2::Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    let flags = document.form_field_flags().expect("flags");
    assert!(!fields.is_empty());
    assert_eq!(flags.len(), fields.len());
    assert_eq!(
        flags,
        fields.iter().map(|field| field.flags).collect::<Vec<_>>()
    );
}
