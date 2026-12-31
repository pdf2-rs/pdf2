//! `set_named_template` validates existing `/Templates` targets before writing
//! so a rewrite cannot preserve an invalid target that reopening rejects.

use pdf2::{Document, Error, MutableDocument, NamedTemplateEntry, ObjectId};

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

fn invalid_existing_document() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names [(bad) 5 0 R] >> >> >>"
            .into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Template /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /NotAPage >>".into(),
    ])
}

#[test]
fn rejects_without_mutation_when_existing_target_is_invalid() {
    let base = invalid_existing_document();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let result = edit.set_named_template(&NamedTemplateEntry {
        name: "good".into(),
        template_ref: ObjectId::new(4, 0),
    });
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "expected malformed error, got {result:?}"
    );
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&base), "failed set appended an update");
    assert!(
        saved
            .windows(b"(bad) 5 0 R".len())
            .any(|w| w == b"(bad) 5 0 R"),
        "failed set rewrote the /Templates tree"
    );
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(matches!(
        reopened.named_templates(),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn replacing_the_invalid_entry_writes_a_reopenable_tree() {
    let base = invalid_existing_document();
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.set_named_template(&NamedTemplateEntry {
        name: "bad".into(),
        template_ref: ObjectId::new(4, 0),
    })
    .expect("replace invalid target");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let templates = reopened.named_templates().expect("named templates");
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].name, "bad");
    assert_eq!(templates[0].template_ref, ObjectId::new(4, 0));
}
