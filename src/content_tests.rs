use super::find_operator;

#[test]
fn inline_image_terminator_must_be_a_whole_operator() {
    assert_eq!(find_operator(b"abc EI more", b"EI"), Some(4));
    assert_eq!(find_operator(b"EI", b"EI"), Some(0));
    assert_eq!(
        find_operator(b"tailEIx", b"EI"),
        None,
        "EI inside a word is not the operator"
    );
    assert_eq!(find_operator(b"no terminator", b"EI"), None);
}
