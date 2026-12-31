//! `/Thread` action `/F` reference chains must terminate without exhausting
//! the stack, while direct file-specification values keep working.

use pdf2::{Document, Error, ThreadActionDetail, ThreadDestination};

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn thread_action(action_file: &str, extra: &[&str]) -> Document {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>".to_owned(),
        "<< /Type /Thread >>".to_owned(),
        "<< /Type /Bead /P 3 0 R /R [0 0 1 1] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /A << /S /Thread /F {action_file} /D 4 0 R >> >>"),
    ];
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    Document::open(build_pdf(&objects)).expect("opens")
}

#[test]
fn self_referencing_file_is_malformed() {
    let document = thread_action("7 0 R", &["7 0 R"]);
    let result = document.page_annotation_thread_actions(0);
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "expected malformed for self reference, got {result:?}"
    );
}

#[test]
fn mutually_referencing_files_are_malformed() {
    let document = thread_action("7 0 R", &["8 0 R", "7 0 R"]);
    let result = document.page_annotation_thread_actions(0);
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "expected malformed for mutual reference, got {result:?}"
    );
}

#[test]
fn valid_file_string_and_file_spec_dictionary_still_work() {
    for (value, expected) in [
        ("(story.pdf)", "story.pdf"),
        ("<< /UF (story.pdf) >>", "story.pdf"),
        ("<< /F (story.pdf) >>", "story.pdf"),
    ] {
        let document = thread_action(value, &[]);
        let actions = document
            .page_annotation_thread_actions(0)
            .expect("thread actions");
        assert_eq!(
            actions[0],
            Some(ThreadActionDetail {
                file: Some(expected.to_owned()),
                destination: ThreadDestination::Reference(pdf2::ObjectId::new(4, 0)),
                bead: None,
            }),
            "for {value}"
        );
    }
}

#[test]
fn reference_chain_to_file_specification_resolves() {
    let document = thread_action("7 0 R", &["(story.pdf)"]);
    let actions = document
        .page_annotation_thread_actions(0)
        .expect("thread actions");
    assert_eq!(
        actions[0].as_ref().and_then(|a| a.file.as_deref()),
        Some("story.pdf")
    );
}
