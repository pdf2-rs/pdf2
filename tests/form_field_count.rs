#[test]
fn form_field_count_matches_fields() {
    let document = pdf2::Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert!(!fields.is_empty());
    assert_eq!(document.form_field_count().expect("count"), fields.len());
    let text = pdf2::Document::open(include_bytes!("fixtures/text.pdf")).expect("opens");
    assert_eq!(text.form_field_count().expect("count"), 0);
}
