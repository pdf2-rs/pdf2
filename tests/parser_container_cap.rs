use pdf2::Error;
use pdf2::parser::parse_object;

#[test]
fn oversized_array_is_refused() {
    let mut input = b"[".to_vec();
    for _ in 0..=65_536 {
        input.extend_from_slice(b"0 ");
    }
    input.push(b']');
    assert!(matches!(
        parse_object(&input),
        Err(Error::TooMany { limit: 65_536, .. })
    ));
}

#[test]
fn oversized_dictionary_is_refused() {
    let mut input = b"<< ".to_vec();
    for index in 0..=65_536 {
        input.extend_from_slice(format!("/K{index} 0 ").as_bytes());
    }
    input.extend_from_slice(b">>");
    assert!(matches!(
        parse_object(&input),
        Err(Error::TooMany { limit: 65_536, .. })
    ));
}
