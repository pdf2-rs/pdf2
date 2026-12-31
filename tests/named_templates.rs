//! Named invisible pages: reading `/Names /Templates` and authoring named
//! templates on `MutableDocument`.

use pdf2::{Document, Error, MutableDocument, NamedTemplateEntry, Object, ObjectId};
use std::fmt::Write as _;

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn open(objects: &[String]) -> Document {
    Document::open(pdf(objects)).expect("opens")
}

fn opened(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("reopens")
}

fn doc_with_names(names: &str, extra: &[String]) -> Document {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /Names {names} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ];
    objects.extend_from_slice(extra);
    open(&objects)
}

fn pairs(count: usize, value: &str) -> String {
    let mut out = String::new();
    for index in 0..count {
        write!(out, "(n{index}) {value} ").expect("format");
    }
    out
}

fn assert_malformed(document: &Document) {
    assert!(
        matches!(document.named_templates(), Err(Error::Malformed { .. })),
        "expected a malformed error, got {:?}",
        document.named_templates()
    );
}

#[test]
fn reads_absent_and_nested_template_trees_sorted() {
    let absent = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]);
    assert!(absent.named_templates().expect("absent").is_empty());
    let no_templates = doc_with_names("<< /Pages << /Names [] >> >>", &[]);
    assert!(
        no_templates
            .named_templates()
            .expect("no templates")
            .is_empty()
    );
    let null_templates = doc_with_names("<< /Templates null >>", &[]);
    assert!(null_templates.named_templates().expect("null").is_empty());

    let document = open(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Templates 6 0 R /JavaScript 11 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Template /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Page /MediaBox [0 0 10 10] >>".into(),
        "<< /Kids [7 0 R 8 0 R] /Limits [(alpha) (zeta)] >>".into(),
        "<< /Names [(zeta) 4 0 R (alpha) 5 0 R] /Limits [(alpha) (zeta)] >>".into(),
        "<< /Names [(beta) 9 0 R] /Limits [(beta) (beta)] >>".into(),
        "<< /MediaBox [0 0 10 10] >>".into(),
        "<< /Names [] >>".into(),
        "<< /Names [] >>".into(),
    ]);
    let templates = document.named_templates().expect("named templates");
    assert_eq!(templates.len(), 3);
    assert_eq!(templates[0].name, "alpha");
    assert_eq!(templates[0].template_ref, ObjectId::new(5, 0));
    assert_eq!(templates[1].name, "beta");
    assert_eq!(templates[1].template_ref, ObjectId::new(9, 0));
    assert_eq!(templates[2].name, "zeta");
    assert_eq!(templates[2].template_ref, ObjectId::new(4, 0));
}

#[test]
fn rejects_malformed_name_trees() {
    assert_malformed(&doc_with_names("[]", &[]));
    assert_malformed(&doc_with_names("<< /Templates [] >>", &[]));
    assert_malformed(&doc_with_names("<< /Templates << /Names (bad) >> >>", &[]));
    assert_malformed(&doc_with_names(
        "<< /Templates << /Names [(a) 4 0 R (unmatched)] >> >>",
        &["<< /Type /Template >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates << /Names [/a 4 0 R] >> >>",
        &["<< /Type /Template >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates << /Names [(a) 4 0 R] >> >>",
        &[],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates << /Names [(a) << /Type /Template >>] >> >>",
        &[],
    ));
    assert_malformed(&doc_with_names("<< /Templates << /Kids (bad) >> >>", &[]));
    assert_malformed(&doc_with_names(
        "<< /Templates << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /NotAPage >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates << /Names [(a) 4 0 R] >> >>",
        &["<< /Kids [] >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates << /Names [(a) 4 0 R (a) 4 0 R] >> >>",
        &["<< /Type /Template >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates 4 0 R >>",
        &["<< /Kids [4 0 R] >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates 4 0 R >>",
        &["<< /Kids [5 0 R] >>".into(), "<< /Kids [4 0 R] >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Templates 4 0 R >>",
        &["<< /Kids [5 0 R 5 0 R] >>".into(), "<< /Names [] >>".into()],
    ));
    let mut deep = Vec::new();
    for index in 0..66 {
        deep.push(format!("<< /Kids [{} 0 R] >>", index + 5));
    }
    deep.push("<< /Names [] >>".into());
    assert_malformed(&doc_with_names("<< /Templates 4 0 R >>", &deep));
}

#[test]
fn caps_named_template_entries_and_names() {
    let exact = doc_with_names(
        &format!("<< /Templates << /Names [{}] >> >>", pairs(4096, "4 0 R")),
        &["<< /Type /Template >>".into()],
    );
    assert_eq!(exact.named_templates().expect("4096 entries").len(), 4096);
    let over = doc_with_names(
        &format!("<< /Templates << /Names [{}] >> >>", pairs(4097, "4 0 R")),
        &["<< /Type /Template >>".into()],
    );
    assert!(matches!(
        over.named_templates(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let long_name = "x".repeat(4097);
    let long = doc_with_names(
        &format!("<< /Templates << /Names [({long_name}) 4 0 R] >> >>"),
        &["<< /Type /Template >>".into()],
    );
    assert!(matches!(
        long.named_templates(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let too_many_names = doc_with_names(
        "<< /Templates << /Names [] >> >>",
        &["<< /Type /Template >>".into()],
    );
    assert!(too_many_names.named_templates().expect("empty").is_empty());
}

fn templates_document() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(Old) [3 0 R /Fit]] >> /JavaScript 9 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Template /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Page /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /NotAPage >>".into(),
        "<< /Names [] >>".into(),
    ])
}

#[test]
fn set_replace_remove_and_clear_round_trip_preserve_siblings() {
    let base = templates_document();
    let mut edit = MutableDocument::new(opened(&base));
    edit.set_named_template(&NamedTemplateEntry {
        name: "cover".into(),
        template_ref: ObjectId::new(6, 0),
    })
    .expect("set template");
    edit.set_named_template(&NamedTemplateEntry {
        name: "appendix".into(),
        template_ref: ObjectId::new(7, 0),
    })
    .expect("set page target");
    edit.set_named_template(&NamedTemplateEntry {
        name: "cover".into(),
        template_ref: ObjectId::new(7, 0),
    })
    .expect("replace");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&base));
    let reopened = opened(&saved[..]);
    let templates = reopened.named_templates().expect("named templates");
    let names: Vec<&str> = templates.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["appendix", "cover"]);
    assert_eq!(templates[0].template_ref, ObjectId::new(7, 0));
    assert_eq!(templates[1].template_ref, ObjectId::new(7, 0));
    assert_eq!(reopened.page_count().expect("pages"), 3);
    let catalog = reopened
        .catalog()
        .expect("catalog")
        .as_dict()
        .cloned()
        .expect("dictionary");
    let Some(Object::Dictionary(names)) = catalog.get(b"Names") else {
        panic!("catalog lacks /Names");
    };
    assert!(names.get(b"Dests").is_some());
    assert_eq!(
        names.get(b"JavaScript"),
        Some(&Object::Reference(ObjectId::new(9, 0)))
    );
    let Some(Object::Dictionary(tree)) = names.get(b"Templates") else {
        panic!("catalog lacks /Templates");
    };
    let Some(Object::Array(written)) = tree.get(b"Names") else {
        panic!("/Templates lacks /Names");
    };
    assert_eq!(written.len(), 4);
    assert_eq!(
        written[0],
        Object::String(pdf2::PdfString::literal(b"appendix".to_vec()))
    );
    assert_eq!(written[1], Object::Reference(ObjectId::new(7, 0)));
    assert_eq!(
        written[2],
        Object::String(pdf2::PdfString::literal(b"cover".to_vec()))
    );
    assert_eq!(written[3], Object::Reference(ObjectId::new(7, 0)));

    let mut edit = MutableDocument::new(opened(&saved[..]));
    edit.set_named_template(&NamedTemplateEntry {
        name: "intro".into(),
        template_ref: ObjectId::new(6, 0),
    })
    .expect("add intro");
    edit.remove_named_template("appendix")
        .expect("remove appendix");
    let saved = edit.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    let names: Vec<String> = reopened
        .named_templates()
        .expect("named templates")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["cover", "intro"]);

    let mut cleared = MutableDocument::new(opened(&saved[..]));
    cleared.clear_named_templates().expect("clear templates");
    let saved = cleared.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    assert!(
        reopened
            .named_templates()
            .expect("named templates")
            .is_empty()
    );
    let catalog = reopened
        .catalog()
        .expect("catalog")
        .as_dict()
        .cloned()
        .expect("dictionary");
    let Some(Object::Dictionary(names)) = catalog.get(b"Names") else {
        panic!("catalog lacks /Names");
    };
    assert!(names.get(b"Dests").is_some());
    assert_eq!(
        names.get(b"JavaScript"),
        Some(&Object::Reference(ObjectId::new(9, 0)))
    );

    let only_templates = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names [(a) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Template >>".into(),
    ]);
    let mut cleared = MutableDocument::new(opened(&only_templates));
    cleared.clear_named_templates().expect("clear templates");
    let saved = cleared.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    assert!(
        reopened
            .named_templates()
            .expect("named templates")
            .is_empty()
    );
    let catalog = reopened
        .catalog()
        .expect("catalog")
        .as_dict()
        .cloned()
        .expect("dictionary");
    assert!(catalog.get(b"Names").is_none());
}

#[test]
fn rejects_invalid_targets_and_keeps_overlay_unchanged() {
    let mut edit = MutableDocument::new(opened(&templates_document()));
    let bad = [
        NamedTemplateEntry {
            name: String::new(),
            template_ref: ObjectId::new(6, 0),
        },
        NamedTemplateEntry {
            name: "missing".into(),
            template_ref: ObjectId::new(99, 0),
        },
        NamedTemplateEntry {
            name: "not-a-page".into(),
            template_ref: ObjectId::new(8, 0),
        },
        NamedTemplateEntry {
            name: "pages-node".into(),
            template_ref: ObjectId::new(2, 0),
        },
        NamedTemplateEntry {
            name: "javascript".into(),
            template_ref: ObjectId::new(9, 0),
        },
        NamedTemplateEntry {
            name: "x".repeat(4097),
            template_ref: ObjectId::new(6, 0),
        },
    ];
    for entry in &bad {
        let result = edit.set_named_template(entry);
        if entry.name.len() > 4096 {
            assert!(matches!(result, Err(Error::TooMany { limit: 4096, .. })));
        } else {
            assert!(matches!(result, Err(Error::Malformed { .. })), "{entry:?}");
        }
    }
    assert!(matches!(
        edit.remove_named_template("missing"),
        Err(Error::Malformed { .. })
    ));
    let saved = edit.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    assert!(
        reopened
            .named_templates()
            .expect("named templates")
            .is_empty()
    );

    let malformed_tree = doc_with_names(
        "<< /Templates << /Names [(a) 4 0 R (a) 4 0 R] >> >>",
        &["<< /Type /Template >>".into()],
    );
    let mut edit = MutableDocument::new(malformed_tree);
    assert!(matches!(
        edit.set_named_template(&NamedTemplateEntry {
            name: "b".into(),
            template_ref: ObjectId::new(4, 0),
        }),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn cap_is_enforced_when_setting_or_replacing_named_templates() {
    let base = pdf(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names [{}] >> >> >>",
            pairs(4096, "4 0 R")
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Template >>".into(),
    ]);
    let mut edit = MutableDocument::new(opened(&base));
    assert!(matches!(
        edit.set_named_template(&NamedTemplateEntry {
            name: "extra".into(),
            template_ref: ObjectId::new(4, 0),
        }),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    edit.set_named_template(&NamedTemplateEntry {
        name: "n0".into(),
        template_ref: ObjectId::new(4, 0),
    })
    .expect("replacing at the cap succeeds");
    let saved = edit.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    assert_eq!(
        reopened.named_templates().expect("named templates").len(),
        4096
    );
}
