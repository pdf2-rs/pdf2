//! Optional content membership `/OCGs` and `/P` policy (§8.11.2.2, Table 97):
//! defaults, policy names, single and array OCG targets, authoring round
//! trips, key preservation, malformed input, bounds and cycles.

use pdf2::{
    Document, MAX_OC_MEMBERSHIP_ENTRIES, MutableDocument, Object, ObjectId,
    OptionalContentMembership, OptionalContentMembershipPolicy,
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

fn membership_pdf(membership: &str, extra: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_string(),
        "<< /Type /OCG /Name (First) >>".to_string(),
        "<< /Type /OCG /Name (Second) >>".to_string(),
        format!("<< {membership} >>"),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> >>".to_string(),
    ];
    objects.extend(extra.iter().map(|body| (*body).to_string()));
    build_pdf(&objects)
}

fn membership(document: &Document) -> OptionalContentMembership {
    document
        .optional_content_membership(ObjectId::new(6, 0))
        .expect("read membership")
}

fn membership_dict(document: &Document) -> pdf2::Dictionary {
    document
        .get_object(ObjectId::new(6, 0))
        .expect("membership object")
        .as_dict()
        .cloned()
        .expect("membership dictionary")
}

fn assert_unrelated_keys_preserved(document: &Document) {
    let dict = membership_dict(document);
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(&b"OCMD"[..])
    );
    match dict.get(b"Custom") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "keep me"),
        other => panic!("custom key was not preserved: {other:?}"),
    }
    assert!(matches!(
        dict.get(b"VE"),
        Some(Object::Array(items)) if items.first().and_then(Object::as_name) == Some(&b"And"[..])
    ));
}

#[test]
fn membership_policy_reads_defaults_and_names() {
    let absent =
        Document::open(membership_pdf("/Type /OCMD /OCGs [4 0 R 5 0 R]", &[])).expect("opens");
    assert_eq!(
        membership(&absent),
        OptionalContentMembership {
            policy: OptionalContentMembershipPolicy::AnyOn,
            groups: vec![ObjectId::new(4, 0), ObjectId::new(5, 0)],
        }
    );
    assert_eq!(
        OptionalContentMembershipPolicy::default(),
        OptionalContentMembershipPolicy::AnyOn
    );

    let null_policy =
        Document::open(membership_pdf("/Type /OCMD /OCGs [4 0 R] /P null", &[])).expect("opens");
    assert_eq!(
        membership(&null_policy).policy,
        OptionalContentMembershipPolicy::AnyOn
    );

    for (name, policy) in [
        ("AllOn", OptionalContentMembershipPolicy::AllOn),
        ("AnyOn", OptionalContentMembershipPolicy::AnyOn),
        ("AnyOff", OptionalContentMembershipPolicy::AnyOff),
        ("AllOff", OptionalContentMembershipPolicy::AllOff),
    ] {
        assert_eq!(policy.as_name(), name);
        let pdf = membership_pdf(&format!("/Type /OCMD /OCGs [4 0 R] /P /{name}"), &[]);
        let document = Document::open(pdf).expect("opens");
        let read = membership(&document);
        assert_eq!(read.policy, policy);
        assert_eq!(read.groups, vec![ObjectId::new(4, 0)]);
    }

    let single = Document::open(membership_pdf("/Type /OCMD /OCGs 4 0 R", &[])).expect("opens");
    assert_eq!(
        membership(&single).groups,
        vec![ObjectId::new(4, 0)],
        "a single OCG dictionary reference is accepted"
    );

    let aliased = Document::open(membership_pdf(
        "/Type /OCMD /OCGs [8 0 R 5 0 R]",
        &["4 0 R"],
    ))
    .expect("opens");
    assert_eq!(
        membership(&aliased).groups,
        vec![ObjectId::new(4, 0), ObjectId::new(5, 0)],
        "aliases resolve to terminal OCG ids"
    );

    let single_alias =
        Document::open(membership_pdf("/Type /OCMD /OCGs 8 0 R", &["4 0 R"])).expect("opens");
    assert_eq!(membership(&single_alias).groups, vec![ObjectId::new(4, 0)]);

    let absent_groups =
        Document::open(membership_pdf("/Type /OCMD /P /AllOff", &[])).expect("opens");
    assert_eq!(
        membership(&absent_groups),
        OptionalContentMembership {
            policy: OptionalContentMembershipPolicy::AllOff,
            groups: Vec::new(),
        }
    );

    let untyped = Document::open(membership_pdf("/OCGs [4 0 R]", &[])).expect("opens");
    assert_eq!(membership(&untyped).groups, vec![ObjectId::new(4, 0)]);
}

#[test]
fn membership_policy_round_trips_and_clears_preserving_keys() {
    let source = Document::open(membership_pdf(
        "/Type /OCMD /OCGs [4 0 R] /P /AnyOn /VE [/And 4 0 R] /Custom (keep me)",
        &[],
    ))
    .expect("opens");
    let mut edit = MutableDocument::new(source);

    edit.set_optional_content_membership_policy(
        ObjectId::new(6, 0),
        Some(OptionalContentMembershipPolicy::AnyOff),
    )
    .expect("set policy");
    let saved = edit.save_incremental().expect("save policy");
    let reopened = Document::open(&saved[..]).expect("reopen policy");
    let read = membership(&reopened);
    assert_eq!(read.policy, OptionalContentMembershipPolicy::AnyOff);
    assert_eq!(read.groups, vec![ObjectId::new(4, 0)]);
    assert_eq!(
        membership_dict(&reopened)
            .get(b"P")
            .and_then(Object::as_name),
        Some(&b"AnyOff"[..])
    );
    assert_unrelated_keys_preserved(&reopened);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_optional_content_membership_groups(ObjectId::new(6, 0), Some(&[ObjectId::new(5, 0)]))
        .expect("set groups");
    let saved = edit.save_incremental().expect("save groups");
    let reopened = Document::open(&saved[..]).expect("reopen groups");
    let read = membership(&reopened);
    assert_eq!(read.policy, OptionalContentMembershipPolicy::AnyOff);
    assert_eq!(read.groups, vec![ObjectId::new(5, 0)]);
    assert_eq!(
        membership_dict(&reopened)
            .get(b"P")
            .and_then(Object::as_name),
        Some(&b"AnyOff"[..])
    );
    assert_unrelated_keys_preserved(&reopened);

    let mut clear_policy = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear_policy
        .set_optional_content_membership_policy(ObjectId::new(6, 0), None)
        .expect("clear policy");
    let saved = clear_policy.save_incremental().expect("save clear policy");
    let reopened = Document::open(&saved[..]).expect("reopen clear policy");
    assert_eq!(
        membership(&reopened).policy,
        OptionalContentMembershipPolicy::AnyOn
    );
    assert_eq!(membership(&reopened).groups, vec![ObjectId::new(5, 0)]);
    assert!(membership_dict(&reopened).get(b"P").is_none());
    assert_unrelated_keys_preserved(&reopened);

    let mut clear_groups = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear_groups
        .set_optional_content_membership_groups(ObjectId::new(6, 0), None)
        .expect("clear groups");
    let saved = clear_groups.save_incremental().expect("save clear groups");
    let reopened = Document::open(&saved[..]).expect("reopen clear groups");
    assert_eq!(
        membership(&reopened),
        OptionalContentMembership {
            policy: OptionalContentMembershipPolicy::AnyOn,
            groups: Vec::new(),
        }
    );
    assert!(membership_dict(&reopened).get(b"OCGs").is_none());
    assert_unrelated_keys_preserved(&reopened);
}

#[test]
fn malformed_membership_policy_and_groups_are_refused() {
    for entry in [
        "/Type /OCMD /P /Bogus",
        "/Type /OCMD /P 5",
        "/Type /OCMD /P (AnyOn)",
        "/Type /OCMD /OCGs (x)",
        "/Type /OCMD /OCGs [3 0 R]",
        "/Type /OCMD /OCGs [6 0 R]",
        "/Type /OCMD /OCGs [/And 4 0 R]",
        "/Type /OCMD /OCGs [<< /Type /OCG >>]",
        "/Type /OCMD /OCGs 99 0 R",
        "/Type /OCMD /OCGs [99 0 R]",
        "/Type /OCMD /OCGs 8 0 R",
        "/Type /OCMD /OCGs [8 0 R]",
    ] {
        let extra: &[&str] = if entry.contains("8 0 R") {
            &["9 0 R", "8 0 R"]
        } else {
            &[]
        };
        let document = Document::open(membership_pdf(entry, extra)).expect("opens");
        assert!(
            document
                .optional_content_membership(ObjectId::new(6, 0))
                .is_err(),
            "{entry} should be refused"
        );
    }

    let non_ocmd = Document::open(build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Custom /P /AllOn >>".into(),
    ]))
    .expect("opens");
    assert!(
        non_ocmd
            .optional_content_membership(ObjectId::new(4, 0))
            .is_err(),
        "a non-OCMD dictionary is refused"
    );

    let document = Document::open(membership_pdf("/Type /OCMD /OCGs [4 0 R]", &[])).expect("opens");
    assert!(
        document
            .optional_content_membership(ObjectId::new(4, 0))
            .is_err(),
        "an OCG is not an OCMD target"
    );
    assert!(
        document
            .optional_content_membership(ObjectId::new(99, 0))
            .is_err(),
        "a missing target is refused"
    );
}

#[test]
fn membership_policy_read_bounds_and_cycles() {
    let mut at_limit = String::from("/Type /OCMD /OCGs [");
    for index in 0..MAX_OC_MEMBERSHIP_ENTRIES {
        if index > 0 {
            at_limit.push(' ');
        }
        at_limit.push_str("4 0 R");
    }
    at_limit.push(']');
    let allowed = Document::open(membership_pdf(&at_limit, &[])).expect("opens");
    assert_eq!(membership(&allowed).groups.len(), MAX_OC_MEMBERSHIP_ENTRIES);

    at_limit.insert_str(at_limit.len() - 1, " 4 0 R");
    let over = Document::open(membership_pdf(&at_limit, &[])).expect("opens");
    assert!(
        over.optional_content_membership(ObjectId::new(6, 0))
            .is_err(),
        "array entries past the limit are refused"
    );

    let cyclic_ocgs = Document::open(membership_pdf(
        "/Type /OCMD /OCGs 8 0 R",
        &["9 0 R", "8 0 R"],
    ))
    .expect("opens");
    assert!(
        cyclic_ocgs
            .optional_content_membership(ObjectId::new(6, 0))
            .is_err(),
        "cyclic /OCGs alias chains are refused"
    );

    let cyclic_type = Document::open(membership_pdf(
        "/Type 8 0 R /OCGs [4 0 R]",
        &["9 0 R", "8 0 R"],
    ))
    .expect("opens");
    assert!(
        cyclic_type
            .optional_content_membership(ObjectId::new(6, 0))
            .is_err(),
        "cyclic /Type alias chains are refused"
    );

    let deep: Vec<String> = (0..40).map(|index| format!("{} 0 R", 9 + index)).collect();
    let deep_refs: Vec<&str> = deep.iter().map(String::as_str).collect();
    let too_deep =
        Document::open(membership_pdf("/Type /OCMD /OCGs 8 0 R", &deep_refs)).expect("opens");
    assert!(
        too_deep
            .optional_content_membership(ObjectId::new(6, 0))
            .is_err(),
        "chains deeper than 32 are refused"
    );
}

#[test]
fn membership_policy_authoring_validates_targets_bounds_and_is_atomic() {
    let source = Document::open(membership_pdf(
        "/Type /OCMD /OCGs [4 0 R] /P /AnyOn /VE [/And 4 0 R] /Custom (keep me)",
        &[],
    ))
    .expect("opens");
    let mut edit = MutableDocument::new(source);
    let before = edit.save_incremental().expect("baseline");

    assert!(
        edit.set_optional_content_membership_policy(
            ObjectId::new(4, 0),
            Some(OptionalContentMembershipPolicy::AllOn),
        )
        .is_err(),
        "an OCG is not an OCMD target"
    );
    assert!(
        edit.set_optional_content_membership_groups(
            ObjectId::new(4, 0),
            Some(&[ObjectId::new(4, 0)]),
        )
        .is_err(),
        "an OCG is not an OCMD target"
    );
    assert!(
        edit.set_optional_content_membership_policy(ObjectId::new(99, 0), None)
            .is_err(),
        "a missing target is refused"
    );
    assert!(
        edit.set_optional_content_membership_groups(
            ObjectId::new(6, 0),
            Some(&[ObjectId::new(99, 0)]),
        )
        .is_err(),
        "a missing group is refused"
    );
    assert!(
        edit.set_optional_content_membership_groups(
            ObjectId::new(6, 0),
            Some(&[ObjectId::new(3, 0)]),
        )
        .is_err(),
        "a group that is not a dictionary is refused"
    );
    assert!(
        edit.set_optional_content_membership_groups(
            ObjectId::new(6, 0),
            Some(&[ObjectId::new(6, 0)]),
        )
        .is_err(),
        "an OCMD is not an OCG"
    );
    let too_many = vec![ObjectId::new(4, 0); MAX_OC_MEMBERSHIP_ENTRIES + 1];
    assert!(
        edit.set_optional_content_membership_groups(ObjectId::new(6, 0), Some(&too_many))
            .is_err(),
        "groups past the limit are refused"
    );
    let after = edit.save_incremental().expect("unchanged");
    assert_eq!(before, after, "refusals leave the document unchanged");
}
