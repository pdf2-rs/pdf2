//! Optional-content group `/Usage /User` authoring through indirect `/Usage`
//! dictionaries and shared references.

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

fn shared_pdf(usage_object: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (First) /Intent /Design /Custom (keep) /Usage 6 0 R >>".into(),
        "<< /Type /OCG /Name (Second) /Usage 6 0 R >>".into(),
        usage_object.into(),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /ON [4 0 R 5 0 R] >> >>".into(),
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

fn usage_object(document: &Document, id: ObjectId) -> Dictionary {
    document
        .get_object(id)
        .expect("usage object")
        .as_dict()
        .cloned()
        .expect("usage dictionary")
}

fn individual(name: &str) -> OptionalContentUsageUser {
    OptionalContentUsageUser {
        user_type: OptionalContentUsageUserType::Individual,
        names: vec![name.into()],
    }
}

#[test]
fn user_set_updates_indirect_usage_and_preserves_reference() {
    let source = shared_pdf("<< /Language (en-US) /Custom (keep) >>");
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    edit.set_optional_content_group_usage_user(ObjectId::new(4, 0), Some(&individual("Alice")))
        .expect("set user");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("reads user"),
        Some(individual("Alice"))
    );
    let group = group_dict(&reopened, ObjectId::new(4, 0));
    assert_eq!(
        group.get(b"Usage"),
        Some(&Object::Reference(ObjectId::new(6, 0))),
        "indirect reference preserved"
    );
    match group.get(b"Custom") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "keep"),
        other => panic!("group custom key lost: {other:?}"),
    }
    let usage = usage_object(&reopened, ObjectId::new(6, 0));
    assert!(usage.get(b"User").is_some(), "usage object updated");
    assert!(usage.get(b"Language").is_some(), "usage keys preserved");
    assert!(usage.get(b"Custom").is_some(), "usage custom key preserved");
}

#[test]
fn user_set_updates_shared_indirect_usage_for_every_group() {
    let source = shared_pdf("<< /Custom (keep) >>");
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    edit.set_optional_content_group_usage_user(ObjectId::new(4, 0), Some(&individual("Alice")))
        .expect("set via first");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    for id in [ObjectId::new(4, 0), ObjectId::new(5, 0)] {
        assert_eq!(
            reopened
                .optional_content_group_usage_user(id)
                .expect("reads shared user"),
            Some(individual("Alice")),
            "group {id:?} sees shared update"
        );
        assert_eq!(
            group_dict(&reopened, id).get(b"Usage"),
            Some(&Object::Reference(ObjectId::new(6, 0)))
        );
    }
    assert!(
        usage_object(&reopened, ObjectId::new(6, 0))
            .get(b"Custom")
            .is_some()
    );

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    edit.set_optional_content_group_usage_user(ObjectId::new(5, 0), Some(&individual("Bob")))
        .expect("set via second");
    let saved = edit.save_incremental().expect("saves second");
    let reopened = Document::open(&saved[..]).expect("reopens second");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("reads shared user"),
        Some(individual("Bob"))
    );
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(5, 0))
            .expect("reads shared user"),
        Some(individual("Bob"))
    );
}

#[test]
fn user_set_follows_indirect_usage_chain_and_updates_target() {
    let source = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 8 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Chained) /Usage 6 0 R >>".into(),
        "<< /Type /OCG /Name (Other) /Usage << /Language (de) >> >>".into(),
        "7 0 R".into(),
        "<< /Custom (keep) >>".into(),
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /ON [4 0 R 5 0 R] >> >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    edit.set_optional_content_group_usage_user(ObjectId::new(4, 0), Some(&individual("Alice")))
        .expect("set chained user");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("reads user"),
        Some(individual("Alice"))
    );
    assert_eq!(
        group_dict(&reopened, ObjectId::new(4, 0)).get(b"Usage"),
        Some(&Object::Reference(ObjectId::new(6, 0))),
        "chain head reference preserved"
    );
    assert_eq!(
        reopened
            .get_object(ObjectId::new(6, 0))
            .expect("chain head"),
        Object::Reference(ObjectId::new(7, 0)),
        "chain head left unchanged"
    );
    assert!(
        usage_object(&reopened, ObjectId::new(7, 0))
            .get(b"User")
            .is_some(),
        "chain target updated"
    );
    assert!(
        usage_object(&reopened, ObjectId::new(7, 0))
            .get(b"Custom")
            .is_some()
    );
}

#[test]
fn user_clear_updates_indirect_usage_and_is_noop_without_user() {
    let source = shared_pdf("<< /Language (fr) /User << /Type /Org /Name (ACME) >> >>");
    let mut noop = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    noop.set_optional_content_group_usage_user(ObjectId::new(4, 0), None)
        .expect("clears user");
    let cleared = noop.save_incremental().expect("saves clear");
    let reopened = Document::open(&cleared[..]).expect("reopens clear");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("reads cleared"),
        None
    );
    assert_eq!(
        group_dict(&reopened, ObjectId::new(4, 0)).get(b"Usage"),
        Some(&Object::Reference(ObjectId::new(6, 0))),
        "indirect reference preserved on clear"
    );
    let usage = usage_object(&reopened, ObjectId::new(6, 0));
    assert!(usage.get(b"User").is_none(), "user removed from object");
    assert!(usage.get(b"Language").is_some(), "other usage keys kept");

    let mut absent = MutableDocument::new(
        Document::open(
            &build_pdf(&[
                "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
                "<< /Type /OCG /Name (Indirect) /Usage 6 0 R >>".into(),
                "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
                "<< /Language (fr) >>".into(),
            ])[..],
        )
        .expect("opens"),
    );
    absent
        .set_optional_content_group_usage_user(ObjectId::new(4, 0), None)
        .expect("clearing absent indirect user");
    assert!(
        absent.changes().is_empty(),
        "clearing absent indirect user changes nothing"
    );

    let mut empty = MutableDocument::new(
        Document::open(
            &build_pdf(&[
                "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
                "<< /Type /OCG /Name (Indirect) /Usage 6 0 R >>".into(),
                "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
                "<< /User << /Type /Org /Name (ACME) >> >>".into(),
            ])[..],
        )
        .expect("opens"),
    );
    empty
        .set_optional_content_group_usage_user(ObjectId::new(4, 0), None)
        .expect("clears last entry");
    let saved = empty.save_incremental().expect("saves empty");
    let reopened = Document::open(&saved[..]).expect("reopens empty");
    assert_eq!(
        reopened
            .optional_content_group_usage_user(ObjectId::new(4, 0))
            .expect("reads cleared"),
        None
    );
    assert_eq!(
        group_dict(&reopened, ObjectId::new(4, 0)).get(b"Usage"),
        Some(&Object::Reference(ObjectId::new(6, 0))),
        "empty indirect usage keeps its reference"
    );
    assert!(usage_object(&reopened, ObjectId::new(6, 0)).is_empty());
}

#[test]
fn user_set_refuses_malformed_indirect_usage_atomically() {
    for usage in ["42", "6 0 R", "(not a dictionary)"] {
        let source = if usage == "6 0 R" {
            build_pdf(&[
                "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
                "<< /Type /OCG /Name (Bad) /Usage 6 0 R >>".into(),
                "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
                "7 0 R".into(),
                "42".into(),
            ])
        } else {
            build_pdf(&[
                "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
                format!("<< /Type /OCG /Name (Bad) /Usage {usage} >>"),
                "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
            ])
        };
        let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
        assert!(
            edit.set_optional_content_group_usage_user(
                ObjectId::new(4, 0),
                Some(&individual("Alice")),
            )
            .is_err(),
            "{usage} must be refused"
        );
        assert!(edit.changes().is_empty(), "{usage} leaves no changes");
    }
}
