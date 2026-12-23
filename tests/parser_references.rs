use pdf2::{Object, ObjectId, parse_object};

#[test]
fn references_tolerate_trivia_between_their_tokens() {
    assert_eq!(
        parse_object(b"12 % generation\n 0 R").expect("reference with comment"),
        Object::reference(ObjectId::new(12, 0))
    );
    assert_eq!(
        parse_object(b"[12\t0\r\nR]").expect("reference with mixed whitespace"),
        Object::array([Object::reference(ObjectId::new(12, 0))])
    );
    assert!(parse_object(b"12 0 Rx").is_err());
    assert!(parse_object(b"12 0.0 R").is_err());
}
