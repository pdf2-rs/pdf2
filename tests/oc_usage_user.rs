//! Optional-content group `/Usage /User` audience dictionaries (8.11.4.4,
//! Table 100): reading, authoring, clearing, preservation of other usage and
//! group keys and bounded refusals.

use pdf2::{
    Dictionary, Document, MutableDocument, Object, ObjectId, OptionalContentUsageUser,
    OptionalContentUsageUserType,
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

fn usage_pdf(usage: Option<&str>) -> Vec<u8> {
    let group = match usage {
        Some(usage) => {
            format!("<< /Type /OCG /Name (Existing) /Intent /Design /Custom (keep me) {usage} >>")
        }
        None => "<< /Type /OCG /Name (Existing) /Intent /Design /Custom (keep me) >>".to_string(),
    };
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_string(),
        group,
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".to_string(),
    ])
}

fn group_dict(document: &Document, id: ObjectId) -> Dictionary {
    document
        .get_object(id)
        .expect("group object")
        .as_dict()
        .cloned()
        .expect("group dictionary")
}

fn assert_group_keys_preserved(document: &Document) {
    let dict = group_dict(document, ObjectId::new(4, 0));
    match dict.get(b"Name") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "Existing"),
        other => panic!("group name was not preserved: {other:?}"),
    }
    assert_eq!(
        dict.get(b"Intent").and_then(Object::as_name),
        Some(&b"Design"[..])
    );
    match dict.get(b"Custom") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "keep me"),
        other => panic!("custom key was not preserved: {other:?}"),
    }
}

#[test]
fn user_reads_string_array_and_absence() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 8 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Individual) /Usage << /User << /Type /Ind /Name (Alice) >> >> >>"
            .into(),
        "<< /Type /OCG /Name (Roles) /Usage << /User << /Type /Ttl /Name [(Manager) (Director)] >> >> >>"
            .into(),
        "<< /Type /OCG /Name (Org) /Usage << /User << /Type /Org /Name (ACME) >> >> >>".into(),
        "<< /Type /OCG /Name (OtherUsage) /Usage << /View << /ViewState /OFF >> >> >>".into(),
        "<< /OCGs [4 0 R 5 0 R 6 0 R 7 0 R] /D << /BaseState /ON /ON [4 0 R 5 0 R 6 0 R 7 0 R] >> >>"
            .into(),
    ]);
    let document = Document::open(pdf).expect("opens");

    assert_eq!(
        document
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("read individual"),
        Some(OptionalContentUsageUser {
            user_type: OptionalContentUsageUserType::Individual,
            names: vec!["Alice".into()],
        })
    );
    assert_eq!(
        document
            .optional_content_group_usage_user(ObjectId::new(5, 0))
            .expect("read titles"),
        Some(OptionalContentUsageUser {
            user_type: OptionalContentUsageUserType::Title,
            names: vec!["Manager".into(), "Director".into()],
        })
    );
    assert_eq!(
        document
            .optional_content_group_usage_user(ObjectId::new(6, 0))
            .expect("read organization"),
        Some(OptionalContentUsageUser {
            user_type: OptionalContentUsageUserType::Organization,
            names: vec!["ACME".into()],
        })
    );
    assert_eq!(
        document
            .optional_content_group_usage_user(ObjectId::new(7, 0))
            .expect("read without user"),
        None
    );
    assert!(
        document
            .optional_content_group_usage_user(ObjectId::new(99, 0))
            .is_err(),
        "undeclared group is refused"
    );
}

#[test]
fn user_reads_indirect_dictionary() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Indirect) /Usage << /User 6 0 R >> >>".into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
        "<< /Type /Org /Name (ACME) >>".into(),
    ]);
    let document = Document::open(pdf).expect("opens");
    assert_eq!(
        document
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("read indirect"),
        Some(OptionalContentUsageUser {
            user_type: OptionalContentUsageUserType::Organization,
            names: vec!["ACME".into()],
        })
    );
}

#[test]
fn user_reading_refuses_malformed_entries_and_caps() {
    let long = "a".repeat(5000);
    let many = " (person)".repeat(4097);
    let mut results: Vec<(&str, Vec<u8>)> = Vec::new();
    for (label, user) in [
        ("user not a dictionary", "/Usage << /User (Alice) >>"),
        ("missing type", "/Usage << /User << /Name (Alice) >> >>"),
        (
            "unsupported type",
            "/Usage << /User << /Type /Bad /Name (Alice) >> >>",
        ),
        (
            "type not a name",
            "/Usage << /User << /Type (Ind) /Name (Alice) >> >>",
        ),
        ("missing name", "/Usage << /User << /Type /Ind >> >>"),
        (
            "empty array",
            "/Usage << /User << /Type /Ind /Name [] >> >>",
        ),
        (
            "empty string",
            "/Usage << /User << /Type /Ind /Name () >> >>",
        ),
        (
            "empty array entry",
            "/Usage << /User << /Type /Ind /Name [(Alice) ()] >> >>",
        ),
        (
            "non-string name",
            "/Usage << /User << /Type /Ind /Name /Alice >> >>",
        ),
        (
            "non-string array entry",
            "/Usage << /User << /Type /Ind /Name [(Alice) /Bob] >> >>",
        ),
    ] {
        results.push((label, usage_pdf(Some(user))));
    }
    results.push((
        "oversized name",
        usage_pdf(Some(&format!(
            "/Usage << /User << /Type /Ind /Name ({long}) >> >>"
        ))),
    ));
    results.push((
        "oversized array entry",
        usage_pdf(Some(&format!(
            "/Usage << /User << /Type /Ind /Name [(ok) ({long})] >> >>"
        ))),
    ));
    results.push((
        "too many names",
        usage_pdf(Some(&format!(
            "/Usage << /User << /Type /Ind /Name [{many}] >> >>"
        ))),
    ));
    for (label, pdf) in results {
        let document = Document::open(pdf).expect("opens");
        assert!(
            document
                .optional_content_group_usage_user(ObjectId::new(4, 0))
                .is_err(),
            "{label} must be refused"
        );
        assert!(
            document.optional_content().is_ok(),
            "{label} must not break the default configuration read"
        );
    }
}

#[test]
fn user_authoring_round_trips_preserves_usage_and_group_keys() {
    let source = usage_pdf(Some(
        "/Usage << /View << /ViewState /OFF >> /CreatorInfo << /Creator (Existing App) >> /Language (en-US) >>",
    ));
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    let individual = OptionalContentUsageUser {
        user_type: OptionalContentUsageUserType::Individual,
        names: vec!["Alice".into()],
    };
    edit.set_optional_content_group_usage_user(ObjectId::new(4, 0), Some(&individual))
        .expect("set individual");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("read back"),
        Some(individual.clone())
    );
    let usage = reopened
        .optional_content_group_usage(ObjectId::new(4, 0))
        .expect("read usage")
        .expect("usage present");
    assert_eq!(
        usage.view_state,
        pdf2::OptionalContentUsageState::Off,
        "existing View state is preserved"
    );
    assert_eq!(
        usage
            .creator_info
            .as_ref()
            .map(|info| info.creator.as_str()),
        Some("Existing App")
    );
    assert_eq!(usage.language.as_deref(), Some("en-US"));
    assert_group_keys_preserved(&reopened);
    let dict = group_dict(&reopened, ObjectId::new(4, 0));
    let Some(Object::Dictionary(usage)) = dict.get(b"Usage") else {
        panic!("usage dictionary missing");
    };
    let Some(Object::Dictionary(user)) = usage.get(b"User") else {
        panic!("user dictionary missing");
    };
    assert_eq!(
        user.get(b"Type").and_then(Object::as_name),
        Some(&b"Ind"[..])
    );
    assert!(
        matches!(user.get(b"Name"), Some(Object::String(_))),
        "a single name is written as a text string"
    );
    assert_eq!(user.len(), 2, "only /Type and /Name are written");

    let roles = OptionalContentUsageUser {
        user_type: OptionalContentUsageUserType::Title,
        names: vec!["Manager".into(), "Director".into()],
    };
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_optional_content_group_usage_user(ObjectId::new(4, 0), Some(&roles))
        .expect("set roles");
    let saved = edit.save_incremental().expect("save roles");
    let reopened = Document::open(&saved[..]).expect("reopen roles");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("read roles"),
        Some(roles)
    );
    let dict = group_dict(&reopened, ObjectId::new(4, 0));
    let Some(Object::Dictionary(usage)) = dict.get(b"Usage") else {
        panic!("usage dictionary missing");
    };
    let Some(Object::Dictionary(user)) = usage.get(b"User") else {
        panic!("user dictionary missing");
    };
    assert_eq!(
        user.get(b"Type").and_then(Object::as_name),
        Some(&b"Ttl"[..])
    );
    assert!(
        matches!(user.get(b"Name"), Some(Object::Array(entries)) if entries.len() == 2),
        "several names are written as an array"
    );
    assert_group_keys_preserved(&reopened);

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_optional_content_group_usage_user(ObjectId::new(4, 0), None)
        .expect("clear user");
    let cleared = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&cleared[..]).expect("reopen clear");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("read cleared"),
        None
    );
    let usage = reopened
        .optional_content_group_usage(ObjectId::new(4, 0))
        .expect("read usage after clear")
        .expect("usage remains");
    assert_eq!(usage.language.as_deref(), Some("en-US"));
    assert_eq!(
        usage
            .creator_info
            .as_ref()
            .map(|info| info.creator.as_str()),
        Some("Existing App")
    );
    assert_group_keys_preserved(&reopened);
}

#[test]
fn user_clear_removes_empty_usage_and_set_creates_usage() {
    let source = usage_pdf(None);
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    let user = OptionalContentUsageUser {
        user_type: OptionalContentUsageUserType::Organization,
        names: vec!["ACME".into()],
    };
    edit.set_optional_content_group_usage_user(ObjectId::new(4, 0), Some(&user))
        .expect("set user");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("read user"),
        Some(user)
    );
    assert_group_keys_preserved(&reopened);

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_optional_content_group_usage_user(ObjectId::new(4, 0), None)
        .expect("clear user");
    let cleared = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&cleared[..]).expect("reopen clear");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("read cleared"),
        None
    );
    assert_eq!(
        reopened
            .optional_content_group_usage(ObjectId::new(4, 0))
            .expect("read usage"),
        None,
        "clearing the only usage entry removes /Usage"
    );
    assert_group_keys_preserved(&reopened);

    let mut clear_absent = MutableDocument::new(Document::open(&cleared[..]).expect("reopen"));
    clear_absent
        .set_optional_content_group_usage_user(ObjectId::new(4, 0), None)
        .expect("clearing an absent user is a no-op");
}

#[test]
fn user_authoring_refuses_bad_input_atomically() {
    let mut edit = MutableDocument::new(Document::open(usage_pdf(None)).expect("opens"));
    let before = edit.save_incremental().expect("baseline");
    let valid = OptionalContentUsageUser {
        user_type: OptionalContentUsageUserType::Individual,
        names: vec!["Alice".into()],
    };
    assert!(
        edit.set_optional_content_group_usage_user(ObjectId::new(99, 0), Some(&valid))
            .is_err(),
        "undeclared group refused"
    );
    assert!(
        edit.set_optional_content_group_usage_user(
            ObjectId::new(4, 0),
            Some(&OptionalContentUsageUser {
                user_type: OptionalContentUsageUserType::Individual,
                names: Vec::new(),
            }),
        )
        .is_err(),
        "empty name list refused"
    );
    assert!(
        edit.set_optional_content_group_usage_user(
            ObjectId::new(4, 0),
            Some(&OptionalContentUsageUser {
                user_type: OptionalContentUsageUserType::Title,
                names: vec!["Manager".into(), String::new()],
            }),
        )
        .is_err(),
        "empty name refused"
    );
    assert!(
        edit.set_optional_content_group_usage_user(
            ObjectId::new(4, 0),
            Some(&OptionalContentUsageUser {
                user_type: OptionalContentUsageUserType::Organization,
                names: vec!["a".repeat(4097)],
            }),
        )
        .is_err(),
        "oversized name refused"
    );
    assert!(
        edit.set_optional_content_group_usage_user(
            ObjectId::new(4, 0),
            Some(&OptionalContentUsageUser {
                user_type: OptionalContentUsageUserType::Individual,
                names: vec!["p".into(); 4097],
            }),
        )
        .is_err(),
        "too many names refused"
    );
    let after = edit.save_incremental().expect("unchanged");
    assert_eq!(before, after, "refusals leave the document unchanged");
}
