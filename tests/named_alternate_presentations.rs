//! Named alternate presentations: reading `/Names /AlternatePresentations`
//! and authoring them on `MutableDocument`.

use pdf2::{
    Dictionary, Document, Error, MutableDocument, NamedAlternatePresentationEntry, Object, ObjectId,
};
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

fn slideshow(resource: &str) -> String {
    format!(
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [({resource}) 7 0 R] >> /StartResource ({resource}) >>"
    )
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

fn base_objects() -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [(old) 4 0 R] >> /Dests << /Names [(Old) [3 0 R /Fit]] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        slideshow("root.svg"),
        slideshow("other.bin"),
        "<< /JavaScript 1 >>".into(),
        "<< /Type /Filespec /F (root.svg) >>".into(),
    ]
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
        matches!(
            document.named_alternate_presentations(),
            Err(Error::Malformed { .. })
        ),
        "expected a malformed error, got {:?}",
        document.named_alternate_presentations()
    );
}

fn names_entry(document: &Document, key: &[u8]) -> Option<Object> {
    let catalog = document.catalog().expect("catalog");
    let Object::Dictionary(catalog) = catalog else {
        panic!("catalog is not a dictionary");
    };
    let names = catalog.get(b"Names")?;
    let names = match names {
        Object::Dictionary(dict) => dict.clone(),
        _ => panic!("/Names is not a dictionary"),
    };
    names_entry_from(&names, key)
}

fn names_entry_from(names: &Dictionary, key: &[u8]) -> Option<Object> {
    names.get(key).cloned()
}

#[test]
fn reads_absent_and_nested_alternate_presentation_trees_sorted() {
    let absent = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]);
    assert!(
        absent
            .named_alternate_presentations()
            .expect("absent")
            .is_empty()
    );
    let no_entry = doc_with_names("<< /Dests << >> >>", &[]);
    assert!(
        no_entry
            .named_alternate_presentations()
            .expect("no entry")
            .is_empty()
    );
    let null_tree = doc_with_names("<< /AlternatePresentations null >>", &[]);
    assert!(
        null_tree
            .named_alternate_presentations()
            .expect("null tree")
            .is_empty()
    );

    let document = open(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations 8 0 R /JavaScript 11 0 R >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        slideshow("root.svg"),
        slideshow("other.bin"),
        "<< /JavaScript 1 >>".into(),
        "<< /Type /Filespec /F (root.svg) >>".into(),
        "<< /Kids [9 0 R 10 0 R] /Limits [(alpha) (zeta)] >>".into(),
        "<< /Names [(zeta) 4 0 R (alpha) 5 0 R] /Limits [(alpha) (zeta)] >>".into(),
        "<< /Names [(beta) 4 0 R] /Limits [(beta) (beta)] >>".into(),
        "<< /Names [] >>".into(),
    ]);
    let named = document
        .named_alternate_presentations()
        .expect("named alternate presentations");
    assert_eq!(named.len(), 3);
    assert_eq!(named[0].name, "alpha");
    assert_eq!(named[0].presentation_ref, ObjectId::new(5, 0));
    assert_eq!(named[1].name, "beta");
    assert_eq!(named[1].presentation_ref, ObjectId::new(4, 0));
    assert_eq!(named[2].name, "zeta");
    assert_eq!(named[2].presentation_ref, ObjectId::new(4, 0));
}

#[test]
fn rejects_malformed_name_trees_and_targets() {
    assert_malformed(&doc_with_names("[]", &[]));
    assert_malformed(&doc_with_names("<< /AlternatePresentations [] >>", &[]));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names (bad) >> >>",
        &[],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R (unmatched)] >> >>",
        &[slideshow("root.svg")],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [/a 4 0 R] >> >>",
        &[slideshow("root.svg")],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &[],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) << /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) 4 0 R] >> /StartResource (r) >>] >> >>",
        &[slideshow("root.svg")],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Kids (bad) >> >>",
        &[],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R (a) 4 0 R] >> >>",
        &[slideshow("root.svg")],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations 4 0 R >>",
        &["<< /Kids [5 0 R] >>".into(), "<< /Kids [4 0 R] >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations 4 0 R >>",
        &["<< /Kids [5 0 R 5 0 R] >>".into(), "<< /Names [] >>".into()],
    ));
    let mut deep = Vec::new();
    for index in 0..66 {
        deep.push(format!("<< /Kids [{} 0 R] >>", index + 5));
    }
    deep.push("<< /Names [] >>".into());
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations 4 0 R >>",
        &deep,
    ));

    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /NotAShow >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /SlideShow /Subtype /External /Resources << /Names [(r) 5 0 R] >> /StartResource (r) >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /SlideShow /Subtype /Embedded /StartResource (r) >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /SlideShow /Subtype /Embedded /Resources [] /StartResource (r) >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) 5 0 R] >> >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) 5 0 R] >> /StartResource (missing) >>".into()],
    ));
    assert_malformed(&doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R] >> >>",
        &["<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) 5 0 R] >> /StartResource 5 >>".into()],
    ));
}

#[test]
fn caps_alternate_presentation_entries_and_names() {
    let slideshow = slideshow("root.svg");
    let exact = open(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [{}] >> >> >>",
            pairs(4096, "4 0 R")
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        slideshow.clone(),
    ]);
    assert_eq!(
        exact
            .named_alternate_presentations()
            .expect("4096 entries")
            .len(),
        4096
    );
    let over = open(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [{}] >> >> >>",
            pairs(4097, "4 0 R")
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        slideshow.clone(),
    ]);
    assert!(matches!(
        over.named_alternate_presentations(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let long_name = "x".repeat(4097);
    let long = doc_with_names(
        &format!("<< /AlternatePresentations << /Names [({long_name}) 4 0 R] >> >>"),
        &[slideshow],
    );
    assert!(matches!(
        long.named_alternate_presentations(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}

#[test]
fn set_replace_remove_and_clear_round_trip_preserve_siblings() {
    let bytes = pdf(&base_objects());
    let mut edit = MutableDocument::new(opened(&bytes));
    edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
        name: "cover".into(),
        presentation: ObjectId::new(4, 0),
    })
    .expect("set");
    edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
        name: "appendix".into(),
        presentation: ObjectId::new(5, 0),
    })
    .expect("set second");
    edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
        name: "cover".into(),
        presentation: ObjectId::new(5, 0),
    })
    .expect("replace");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&bytes));
    let reopened = opened(&saved[..]);
    let named = reopened
        .named_alternate_presentations()
        .expect("named presentations");
    let names: Vec<&str> = named.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["appendix", "cover", "old"]);
    assert_eq!(named[0].presentation_ref, ObjectId::new(5, 0));
    assert_eq!(named[1].presentation_ref, ObjectId::new(5, 0));
    assert_eq!(named[2].presentation_ref, ObjectId::new(4, 0));
    assert_eq!(
        reopened.named_destinations().expect("dests").len(),
        1,
        "other /Names entries are preserved"
    );
    let Some(Object::Dictionary(tree)) = names_entry(&reopened, b"AlternatePresentations") else {
        panic!("alternate presentations tree is not a dictionary");
    };
    let Object::Array(pairs) = tree.get(b"Names").expect("names array") else {
        panic!("names is not an array");
    };
    let keys: Vec<String> = pairs
        .chunks(2)
        .map(|pair| match &pair[0] {
            Object::String(string) => string.text_value(),
            _ => panic!("key is not a string"),
        })
        .collect();
    assert_eq!(keys, ["appendix", "cover", "old"]);
    let Object::Array(limits) = tree.get(b"Limits").expect("limits") else {
        panic!("limits is not an array");
    };
    assert_eq!(limits.len(), 2);
    match (&limits[0], &limits[1]) {
        (Object::String(first), Object::String(last)) => {
            assert_eq!(first.text_value(), "appendix");
            assert_eq!(last.text_value(), "old");
        }
        _ => panic!("limits are not strings"),
    }

    let mut edit = MutableDocument::new(opened(&saved[..]));
    edit.remove_named_alternate_presentation("old")
        .expect("remove");
    let saved = edit.save_incremental().expect("save remove");
    let reopened = opened(&saved[..]);
    let named = reopened
        .named_alternate_presentations()
        .expect("named presentations");
    assert_eq!(named.len(), 2);
    assert_eq!(reopened.named_destinations().expect("dests").len(), 1);

    let mut edit = MutableDocument::new(opened(&saved[..]));
    edit.clear_named_alternate_presentations().expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = opened(&saved[..]);
    assert!(
        reopened
            .named_alternate_presentations()
            .expect("cleared")
            .is_empty()
    );
    assert_eq!(reopened.named_destinations().expect("dests").len(), 1);
    assert!(names_entry(&reopened, b"AlternatePresentations").is_none());
}

#[test]
fn rejects_invalid_targets_names_and_malformed_existing_trees() {
    let bytes = pdf(&base_objects());
    let mut edit = MutableDocument::new(opened(&bytes));
    assert!(
        edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
            name: "".into(),
            presentation: ObjectId::new(4, 0),
        })
        .is_err()
    );
    assert!(
        edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
            name: "bad".into(),
            presentation: ObjectId::new(6, 0),
        })
        .is_err()
    );
    assert!(
        edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
            name: "missing".into(),
            presentation: ObjectId::new(99, 0),
        })
        .is_err()
    );
    assert!(
        edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
            name: "x".repeat(4097),
            presentation: ObjectId::new(4, 0),
        })
        .is_err()
    );
    assert!(edit.changes().is_empty());

    let malformed = doc_with_names(
        "<< /AlternatePresentations << /Names [(a) 4 0 R (a) 4 0 R] >> >>",
        &[slideshow("root.svg")],
    );
    let mut edit = MutableDocument::new(malformed);
    assert!(
        edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
            name: "new".into(),
            presentation: ObjectId::new(4, 0),
        })
        .is_err()
    );
    assert!(edit.remove_named_alternate_presentation("a").is_err());
    assert!(edit.remove_named_alternate_presentation("").is_err());
    assert!(edit.changes().is_empty());
}

#[test]
fn cap_is_enforced_when_setting_or_replacing_alternate_presentations() {
    let slideshow = slideshow("root.svg");
    let bytes = pdf(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [{}] >> >> >>",
            pairs(4096, "4 0 R")
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        slideshow,
    ]);
    let mut edit = MutableDocument::new(opened(&bytes));
    assert!(matches!(
        edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
            name: "extra".into(),
            presentation: ObjectId::new(4, 0),
        }),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(edit.changes().is_empty());
    edit.set_named_alternate_presentation(&NamedAlternatePresentationEntry {
        name: "n0".into(),
        presentation: ObjectId::new(4, 0),
    })
    .expect("replace keeps the cap");
    let reopened = opened(&edit.save_incremental().expect("save")[..]);
    assert_eq!(
        reopened
            .named_alternate_presentations()
            .expect("still 4096")
            .len(),
        4096
    );
}
