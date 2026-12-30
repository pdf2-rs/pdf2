//! Named visible pages: reading `/Names /Pages` and authoring named pages on
//! `MutableDocument`.

use pdf2::{Document, Error, MutableDocument, NamedPageEntry, NamedPageTarget, Object, ObjectId};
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

fn three_pages() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(Old) [3 0 R /Fit]] >> /JavaScript 6 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>".into(),
        "<< /Names [] >>".into(),
    ])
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
        matches!(document.named_pages(), Err(Error::Malformed { .. })),
        "expected a malformed error, got {:?}",
        document.named_pages()
    );
}

#[test]
fn reads_absent_and_nested_named_page_trees_sorted() {
    let absent = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]);
    assert!(absent.named_pages().expect("absent").is_empty());
    let no_pages = doc_with_names("<< /Dests << >> >>", &[]);
    assert!(no_pages.named_pages().expect("no pages").is_empty());
    let null_pages = doc_with_names("<< /Pages null >>", &[]);
    assert!(null_pages.named_pages().expect("null pages").is_empty());

    let document = open(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Pages 6 0 R /JavaScript 9 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Kids [7 0 R 8 0 R] /Limits [(alpha) (zeta)] >>".into(),
        "<< /Names [(zeta) 5 0 R (alpha) 3 0 R] /Limits [(alpha) (zeta)] >>".into(),
        "<< /Names [(beta) 4 0 R] /Limits [(beta) (beta)] >>".into(),
        "<< /Names [] >>".into(),
    ]);
    let named = document.named_pages().expect("named pages");
    assert_eq!(named.len(), 3);
    assert_eq!(named[0].name, "alpha");
    assert_eq!(named[0].page, Some(0));
    assert_eq!(named[0].page_ref, ObjectId::new(3, 0));
    assert_eq!(named[1].name, "beta");
    assert_eq!(named[1].page, Some(1));
    assert_eq!(named[1].page_ref, ObjectId::new(4, 0));
    assert_eq!(named[2].name, "zeta");
    assert_eq!(named[2].page, Some(2));
    assert_eq!(named[2].page_ref, ObjectId::new(5, 0));

    let outside = open(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Pages << /Names [(outside) 4 0 R] >> >> >>"
            .into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Page >>".into(),
    ]);
    let named = outside.named_pages().expect("page-like outside tree");
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].page, None);
    assert_eq!(named[0].page_ref, ObjectId::new(4, 0));
}

#[test]
fn rejects_malformed_name_trees() {
    assert_malformed(&doc_with_names("[]", &[]));
    assert_malformed(&doc_with_names("<< /Pages [] >>", &[]));
    assert_malformed(&doc_with_names("<< /Pages << /Names (bad) >> >>", &[]));
    assert_malformed(&doc_with_names(
        "<< /Pages << /Names [(a) 4 0 R (unmatched)] >> >>",
        &["<< /Type /Page >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Pages << /Names [/a 4 0 R] >> >>",
        &["<< /Type /Page >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Pages << /Names [(a) 4 0 R] >> >>",
        &[],
    ));
    assert_malformed(&doc_with_names(
        "<< /Pages << /Names [(a) << /Type /Page >>] >> >>",
        &[],
    ));
    assert_malformed(&doc_with_names("<< /Pages << /Kids (bad) >> >>", &[]));
    assert_malformed(&doc_with_names(
        "<< /Pages << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /NotAPage >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Pages << /Names [(a) 4 0 R] >> >>",
        &["<< /Kids [] >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Pages << /Names [(a) 4 0 R (a) 4 0 R] >> >>",
        &["<< /Type /Page >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Pages 4 0 R >>",
        &["<< /Kids [5 0 R] >>".into(), "<< /Kids [4 0 R] >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /Pages 4 0 R >>",
        &["<< /Kids [5 0 R 5 0 R] >>".into(), "<< /Names [] >>".into()],
    ));
    let mut deep = Vec::new();
    for index in 0..66 {
        deep.push(format!("<< /Kids [{} 0 R] >>", index + 5));
    }
    deep.push("<< /Names [] >>".into());
    assert_malformed(&doc_with_names("<< /Pages 4 0 R >>", &deep));
}

#[test]
fn caps_named_page_entries_and_names() {
    let exact = doc_with_names(
        &format!("<< /Pages << /Names [{}] >> >>", pairs(4096, "3 0 R")),
        &[],
    );
    assert_eq!(exact.named_pages().expect("4096 entries").len(), 4096);
    let over = doc_with_names(
        &format!("<< /Pages << /Names [{}] >> >>", pairs(4097, "3 0 R")),
        &[],
    );
    assert!(matches!(
        over.named_pages(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let long_name = "x".repeat(4097);
    let long = doc_with_names(
        &format!("<< /Pages << /Names [({long_name}) 3 0 R] >> >>"),
        &[],
    );
    assert!(matches!(
        long.named_pages(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(
        Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /Pages null >> >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        ]))
        .expect("opens")
        .named_pages()
        .expect("null tree")
        .is_empty()
    );
}

#[test]
fn set_replace_remove_and_clear_round_trip_preserve_siblings() {
    let base = three_pages();
    let mut edit = MutableDocument::new(opened(&three_pages()));
    edit.set_named_page(&NamedPageEntry {
        name: "cover".into(),
        target: NamedPageTarget::Index(0),
    })
    .expect("set by index");
    edit.set_named_page(&NamedPageEntry {
        name: "appendix".into(),
        target: NamedPageTarget::Reference(ObjectId::new(5, 0)),
    })
    .expect("set by reference");
    edit.set_named_page(&NamedPageEntry {
        name: "cover".into(),
        target: NamedPageTarget::Reference(ObjectId::new(4, 0)),
    })
    .expect("replace");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&base));
    let reopened = opened(&saved[..]);
    let named = reopened.named_pages().expect("named pages");
    let names: Vec<&str> = named.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["appendix", "cover"]);
    assert_eq!(named[0].page, Some(2));
    assert_eq!(named[0].page_ref, ObjectId::new(5, 0));
    assert_eq!(named[1].page, Some(1));
    assert_eq!(named[1].page_ref, ObjectId::new(4, 0));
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
        Some(&Object::Reference(ObjectId::new(6, 0)))
    );

    let mut edit = MutableDocument::new(opened(&saved[..]));
    edit.set_named_page(&NamedPageEntry {
        name: "intro".into(),
        target: NamedPageTarget::Index(0),
    })
    .expect("add intro");
    edit.remove_named_page("appendix").expect("remove appendix");
    let saved = edit.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    let names: Vec<String> = reopened
        .named_pages()
        .expect("named pages")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["cover", "intro"]);

    let mut cleared = MutableDocument::new(opened(&saved[..]));
    cleared.clear_named_pages().expect("clear named pages");
    let saved = cleared.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    assert!(reopened.named_pages().expect("named pages").is_empty());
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
        Some(&Object::Reference(ObjectId::new(6, 0)))
    );
    assert_eq!(reopened.page_count().expect("pages"), 3);
}

#[test]
fn rejects_invalid_pages_and_keeps_overlay_unchanged() {
    let mut edit = MutableDocument::new(opened(&three_pages()));
    let bad = [
        NamedPageEntry {
            name: String::new(),
            target: NamedPageTarget::Index(0),
        },
        NamedPageEntry {
            name: "far".into(),
            target: NamedPageTarget::Index(3),
        },
        NamedPageEntry {
            name: "missing-ref".into(),
            target: NamedPageTarget::Reference(ObjectId::new(99, 0)),
        },
        NamedPageEntry {
            name: "pages-node".into(),
            target: NamedPageTarget::Reference(ObjectId::new(2, 0)),
        },
        NamedPageEntry {
            name: "javascript".into(),
            target: NamedPageTarget::Reference(ObjectId::new(6, 0)),
        },
        NamedPageEntry {
            name: "x".repeat(4097),
            target: NamedPageTarget::Index(0),
        },
    ];
    for entry in &bad {
        let result = edit.set_named_page(entry);
        if entry.name.len() > 4096 {
            assert!(matches!(result, Err(Error::TooMany { limit: 4096, .. })));
        } else {
            assert!(matches!(result, Err(Error::Malformed { .. })), "{entry:?}");
        }
    }
    assert!(matches!(
        edit.remove_named_page("missing"),
        Err(Error::Malformed { .. })
    ));
    let saved = edit.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    assert!(reopened.named_pages().expect("named pages").is_empty());

    let direct = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>] /Count 1 >>"
            .into(),
    ]);
    let mut edit = MutableDocument::new(opened(&direct));
    assert!(matches!(
        edit.set_named_page(&NamedPageEntry {
            name: "direct".into(),
            target: NamedPageTarget::Index(0),
        }),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn cap_is_enforced_when_setting_or_replacing_named_pages() {
    let base = pdf(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /Pages << /Names [{}] >> >> >>",
            pairs(4096, "3 0 R")
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]);
    let mut edit = MutableDocument::new(opened(&base));
    assert!(matches!(
        edit.set_named_page(&NamedPageEntry {
            name: "extra".into(),
            target: NamedPageTarget::Index(0),
        }),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    edit.set_named_page(&NamedPageEntry {
        name: "n0".into(),
        target: NamedPageTarget::Index(0),
    })
    .expect("replacing at the cap succeeds");
    let saved = edit.save_incremental().expect("save");
    let reopened = opened(&saved[..]);
    assert_eq!(reopened.named_pages().expect("named pages").len(), 4096);
}
