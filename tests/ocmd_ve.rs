//! Optional content membership visibility expressions (`/VE`, §8.11.2.2):
//! nested reading, authoring round trips, key preservation, malformed input
//! and bounds.

use pdf2::{
    Document, MAX_OC_VISIBILITY_DEPTH, MAX_OC_VISIBILITY_ENTRIES, MutableDocument, Object,
    ObjectId, OptionalContentVisibilityExpression,
};

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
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

fn ve_pdf(entry: Option<&str>) -> Vec<u8> {
    let membership = match entry {
        Some(entry) => {
            format!("<< /Type /OCMD /OCGs [4 0 R 5 0 R] /P /AnyOn /Custom (keep me) {entry} >>")
        }
        None => "<< /Type /OCMD /OCGs [4 0 R 5 0 R] /P /AnyOn /Custom (keep me) >>".to_string(),
    };
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        membership,
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> >>".into(),
    ])
}

fn membership_visibility(document: &Document) -> Option<OptionalContentVisibilityExpression> {
    document
        .optional_content_membership_visibility(ObjectId::new(6, 0))
        .expect("read membership visibility")
}

fn assert_membership_keys_preserved(document: &Document) {
    let dict = document
        .get_object(ObjectId::new(6, 0))
        .expect("membership object")
        .as_dict()
        .cloned()
        .expect("membership dictionary");
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(&b"OCMD"[..])
    );
    assert!(matches!(dict.get(b"OCGs"), Some(Object::Array(_))));
    assert_eq!(
        dict.get(b"P").and_then(Object::as_name),
        Some(&b"AnyOn"[..])
    );
    match dict.get(b"Custom") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "keep me"),
        other => panic!("custom key was not preserved: {other:?}"),
    }
}

#[test]
fn visibility_expression_reads_nested_and_or_not() {
    let pdf = ve_pdf(Some(
        "/VE [/And 4 0 R [/Not 5 0 R] [/Or 4 0 R [/And 5 0 R 4 0 R]]]",
    ));
    let document = Document::open(pdf).expect("opens");
    let expected = OptionalContentVisibilityExpression::And(vec![
        OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0)),
        OptionalContentVisibilityExpression::Not(Box::new(
            OptionalContentVisibilityExpression::Group(ObjectId::new(5, 0)),
        )),
        OptionalContentVisibilityExpression::Or(vec![
            OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0)),
            OptionalContentVisibilityExpression::And(vec![
                OptionalContentVisibilityExpression::Group(ObjectId::new(5, 0)),
                OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0)),
            ]),
        ]),
    ]);
    assert_eq!(membership_visibility(&document), Some(expected));

    let absent = Document::open(ve_pdf(None)).expect("opens");
    assert_eq!(membership_visibility(&absent), None);

    let null = Document::open(ve_pdf(Some("/VE null"))).expect("opens");
    assert_eq!(membership_visibility(&null), None);
}

#[test]
fn visibility_expression_round_trips_and_clears_preserving_keys() {
    let expression = OptionalContentVisibilityExpression::Or(vec![
        OptionalContentVisibilityExpression::And(vec![
            OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0)),
            OptionalContentVisibilityExpression::Not(Box::new(
                OptionalContentVisibilityExpression::Group(ObjectId::new(5, 0)),
            )),
        ]),
        OptionalContentVisibilityExpression::Group(ObjectId::new(5, 0)),
    ]);
    let source = Document::open(ve_pdf(None)).expect("opens");
    let mut edit = MutableDocument::new(source);
    edit.set_optional_content_membership_visibility(ObjectId::new(6, 0), Some(&expression))
        .expect("set expression");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(membership_visibility(&reopened), Some(expression));
    assert_membership_keys_preserved(&reopened);

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_optional_content_membership_visibility(ObjectId::new(6, 0), None)
        .expect("clear expression");
    let cleared = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&cleared[..]).expect("reopen clear");
    assert_eq!(membership_visibility(&reopened), None);
    assert_membership_keys_preserved(&reopened);
    assert!(
        reopened
            .get_object(ObjectId::new(6, 0))
            .expect("membership object")
            .as_dict()
            .expect("membership dictionary")
            .get(b"VE")
            .is_none(),
        "clearing removes /VE"
    );
}

#[test]
fn malformed_visibility_expressions_and_targets_are_refused() {
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    for (label, entry) in [
        ("value not an array", "/VE 5"),
        ("missing operator", "/VE []"),
        ("operator not a name", "/VE [4 0 R]"),
        ("unknown operator", "/VE [/Xor 4 0 R]"),
        ("empty and", "/VE [/And]"),
        ("empty or", "/VE [/Or]"),
        ("empty not", "/VE [/Not]"),
        ("not with two operands", "/VE [/Not 4 0 R 5 0 R]"),
        ("string operand", "/VE [/And (x)]"),
        ("direct dictionary operand", "/VE [/And << /Type /OCG >>]"),
        ("missing operand reference", "/VE [/And 99 0 R]"),
        ("operand not an OCG", "/VE [/And 3 0 R]"),
        ("operand is an OCMD", "/VE [/And 6 0 R]"),
    ] {
        cases.push((label, ve_pdf(Some(entry))));
    }
    for (label, pdf) in cases {
        let document = Document::open(pdf).expect("opens");
        assert!(
            document
                .optional_content_membership_visibility(ObjectId::new(6, 0))
                .is_err(),
            "{label} should be refused"
        );
    }

    let document = Document::open(ve_pdf(Some("/VE [/And 4 0 R]"))).expect("opens");
    assert!(
        document
            .optional_content_membership_visibility(ObjectId::new(4, 0))
            .is_err(),
        "an OCG is not an OCMD target"
    );
    assert!(
        document
            .optional_content_membership_visibility(ObjectId::new(99, 0))
            .is_err(),
        "a missing target is refused"
    );

    let custom = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Custom /VE [/And 4 0 R] >>".into(),
    ]);
    let document = Document::open(custom).expect("opens");
    assert!(
        document
            .optional_content_membership_visibility(ObjectId::new(4, 0))
            .is_err(),
        "a non-OCMD dictionary is refused"
    );
}

#[test]
fn visibility_expression_read_bounds_and_cycles() {
    fn nested_expression(depth: usize) -> String {
        let mut expression = String::from("4 0 R");
        for _ in 0..depth {
            expression = format!("[/And 4 0 R {expression}]");
        }
        expression
    }
    let at_limit = Document::open(ve_pdf(Some(&format!(
        "/VE {}",
        nested_expression(MAX_OC_VISIBILITY_DEPTH)
    ))))
    .expect("opens");
    assert!(membership_visibility(&at_limit).is_some());

    let too_deep = Document::open(ve_pdf(Some(&format!(
        "/VE {}",
        nested_expression(MAX_OC_VISIBILITY_DEPTH + 1)
    ))))
    .expect("opens");
    assert!(
        too_deep
            .optional_content_membership_visibility(ObjectId::new(6, 0))
            .is_err(),
        "depth past the limit is refused"
    );

    let mut flat_limit = String::from("/VE [/Or");
    for _ in 0..(MAX_OC_VISIBILITY_ENTRIES - 1) {
        flat_limit.push_str(" 4 0 R");
    }
    flat_limit.push(']');
    let allowed = Document::open(ve_pdf(Some(&flat_limit))).expect("opens");
    assert!(membership_visibility(&allowed).is_some());

    flat_limit.push_str(" 4 0 R");
    let over = Document::open(ve_pdf(Some(&flat_limit))).expect("opens");
    assert!(
        over.optional_content_membership_visibility(ObjectId::new(6, 0))
            .is_err(),
        "entry count past the limit is refused"
    );

    let cyclic_array = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /Type /OCMD /VE 8 0 R >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> >>".into(),
        "<< /And 9 0 R >>".into(),
        "<< /Or 8 0 R >>".into(),
    ]);
    let document = Document::open(cyclic_array).expect("opens");
    assert!(
        document
            .optional_content_membership_visibility(ObjectId::new(6, 0))
            .is_err(),
        "cyclic nested arrays are refused"
    );

    let cyclic_reference = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /OCG /Name (First) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /Type /OCMD /VE 8 0 R >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> >>".into(),
        "9 0 R".into(),
        "8 0 R".into(),
    ]);
    let document = Document::open(cyclic_reference).expect("opens");
    assert!(
        document
            .optional_content_membership_visibility(ObjectId::new(6, 0))
            .is_err(),
        "cyclic reference chains are refused"
    );
}

#[test]
fn visibility_expression_authoring_refuses_bounds_and_invalid_operands_atomically() {
    let mut edit = MutableDocument::new(Document::open(ve_pdf(None)).expect("opens"));
    let before = edit.save_incremental().expect("baseline");

    let mut deep = OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0));
    for _ in 0..=MAX_OC_VISIBILITY_DEPTH {
        deep = OptionalContentVisibilityExpression::And(vec![deep]);
    }
    // This tree has MAX_OC_VISIBILITY_DEPTH + 1 And nodes.
    assert!(
        edit.set_optional_content_membership_visibility(ObjectId::new(6, 0), Some(&deep))
            .is_err(),
        "depth past the limit is refused"
    );
    assert!(
        edit.set_optional_content_membership_visibility(
            ObjectId::new(6, 0),
            Some(&OptionalContentVisibilityExpression::Group(ObjectId::new(
                4, 0
            )))
        )
        .is_err(),
        "a lone OCG reference is not a visibility expression"
    );
    assert!(
        edit.set_optional_content_membership_visibility(
            ObjectId::new(6, 0),
            Some(&OptionalContentVisibilityExpression::And(Vec::new()))
        )
        .is_err(),
        "an empty /And is refused"
    );
    let too_many = OptionalContentVisibilityExpression::Or(
        (0..MAX_OC_VISIBILITY_ENTRIES)
            .map(|_| OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0)))
            .collect(),
    );
    assert!(
        edit.set_optional_content_membership_visibility(ObjectId::new(6, 0), Some(&too_many))
            .is_err(),
        "entries past the limit are refused"
    );
    let missing_group =
        OptionalContentVisibilityExpression::And(vec![OptionalContentVisibilityExpression::Group(
            ObjectId::new(99, 0),
        )]);
    assert!(
        edit.set_optional_content_membership_visibility(ObjectId::new(6, 0), Some(&missing_group))
            .is_err(),
        "an operand that resolves to no object is refused"
    );
    let non_ocg =
        OptionalContentVisibilityExpression::And(vec![OptionalContentVisibilityExpression::Group(
            ObjectId::new(3, 0),
        )]);
    assert!(
        edit.set_optional_content_membership_visibility(ObjectId::new(6, 0), Some(&non_ocg))
            .is_err(),
        "an operand that is not an OCG is refused"
    );
    assert!(
        edit.set_optional_content_membership_visibility(
            ObjectId::new(4, 0),
            Some(&OptionalContentVisibilityExpression::And(vec![
                OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0)),
            ]))
        )
        .is_err(),
        "an OCG is not an OCMD target"
    );
    let after = edit.save_incremental().expect("unchanged");
    assert_eq!(before, after, "refusals leave the document unchanged");
}
