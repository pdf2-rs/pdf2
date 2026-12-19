#[test]
fn read_only_field_names_are_a_subset_of_field_names() {
    let document = pdf2::Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens");
    let names = document.form_field_names().expect("names");
    let read_only = document.form_field_read_only_names().expect("read-only");
    assert!(read_only.iter().all(|name| names.contains(name)));
    assert!(read_only.len() <= names.len());
}
