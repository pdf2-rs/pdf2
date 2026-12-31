//! Alternate-presentation slideshow target dictionaries are capped at 4096
//! entries when read and when authored.

use pdf2::{Document, Error, MutableDocument, NamedAlternatePresentationEntry, ObjectId};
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

/// A slideshow target whose dictionary holds exactly `total` entries.
fn slideshow_with_entries(total: usize) -> String {
    assert!(total >= 4, "the four required entries are always present");
    let mut out = String::from(
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(root.svg) 5 0 R] >> /StartResource (root.svg)",
    );
    for index in 0..total - 4 {
        write!(out, " /X{index} {index}").expect("format");
    }
    out.push_str(" >>");
    out
}

fn document_with_presentation(target: &str) -> Document {
    open(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [(show) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        target.into(),
        "<< /Type /Filespec /F (root.svg) >>".into(),
    ])
}

fn document_with_target(target: &str) -> Document {
    open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        target.into(),
        "<< /Type /Filespec /F (root.svg) >>".into(),
    ])
}

fn entry(presentation: ObjectId) -> NamedAlternatePresentationEntry {
    NamedAlternatePresentationEntry {
        name: "show".into(),
        presentation,
    }
}

#[test]
fn reads_normal_presentation_target_with_unknown_entries() {
    let document = document_with_presentation(&slideshow_with_entries(8));
    let named = document
        .named_alternate_presentations()
        .expect("normal target");
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].name, "show");
    assert_eq!(named[0].presentation_ref, ObjectId::new(4, 0));
}

#[test]
fn reads_target_at_4096_entries_and_refuses_4097() {
    let exact = document_with_presentation(&slideshow_with_entries(4096));
    assert_eq!(
        exact
            .named_alternate_presentations()
            .expect("4096 entries")
            .len(),
        1
    );
    let over = document_with_presentation(&slideshow_with_entries(4097));
    assert!(
        matches!(
            over.named_alternate_presentations(),
            Err(Error::TooMany { limit: 4096, .. })
        ),
        "expected TooMany for 4097 entries, got {:?}",
        over.named_alternate_presentations()
    );
}

#[test]
fn writes_target_at_4096_entries_and_refuses_4097() {
    let exact_target = slideshow_with_entries(4096);
    let mut edit = MutableDocument::new(document_with_target(&exact_target));
    edit.set_named_alternate_presentation(&entry(ObjectId::new(4, 0)))
        .expect("4096 entries are accepted");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved).expect("reopens");
    assert_eq!(
        reopened
            .named_alternate_presentations()
            .expect("saved target")
            .len(),
        1
    );

    let over_target = slideshow_with_entries(4097);
    let mut edit = MutableDocument::new(document_with_target(&over_target));
    assert!(
        matches!(
            edit.set_named_alternate_presentation(&entry(ObjectId::new(4, 0))),
            Err(Error::TooMany { limit: 4096, .. })
        ),
        "expected TooMany for 4097 entries"
    );
    assert!(edit.changes().is_empty());

    let normal_target = slideshow_with_entries(12);
    let mut edit = MutableDocument::new(document_with_target(&normal_target));
    edit.set_named_alternate_presentation(&entry(ObjectId::new(4, 0)))
        .expect("normal target is accepted");
    let saved = edit.save_incremental().expect("save normal");
    let reopened = Document::open(saved).expect("reopens normal");
    assert_eq!(
        reopened
            .named_alternate_presentations()
            .expect("normal presentation")
            .len(),
        1
    );
}
