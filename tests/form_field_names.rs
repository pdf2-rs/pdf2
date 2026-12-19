#[test]
fn form_field_names_are_qualified() {
    let document = pdf2::Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens");
    let names = document.form_field_names().expect("names");
    assert!(names.iter().any(|name| name == "Name.First"));
    assert_eq!(names.len(), document.form_field_count().expect("count"));
}
