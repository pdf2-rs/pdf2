//! Authoring `/Movie` actions enforces the reader's dictionary entry caps
//! (§12.6.4.16, Table 202).

use pdf2::{Error, MovieAction, MutableDocument, ObjectId};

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

fn extras(count: usize) -> String {
    let mut out = String::new();
    for index in 0..count {
        out.push_str(&format!(" /K{index} 1"));
    }
    out
}

fn fixture(target: &str, action: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>".to_owned(),
        target.to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A {action} >>"),
    ])
}

#[test]
fn oversized_target_annotation_is_refused() {
    // Type, Subtype and Rect plus 4094 extras: 4097 entries.
    let target = format!(
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10]{} >>",
        extras(4094)
    );
    let pdf = fixture(&target, "<< /S /Movie /Annotation 4 0 R >>");
    let mut edit = MutableDocument::new(pdf2::Document::open(&pdf[..]).expect("opens"));
    let action = MovieAction {
        annotation: ObjectId::new(4, 0),
        operation: None,
    };
    assert!(matches!(
        edit.set_page_annotation_movie_action(0, 1, Some(&action)),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn existing_action_at_the_cap_is_preserved_or_refused_when_it_grows() {
    // S, Annotation and Operation plus 4093 extras: exactly 4096 entries, and
    // updating the existing keys keeps it at 4096.
    let full = format!(
        "<< /S /Movie /Annotation 4 0 R /Operation /Pause{} >>",
        extras(4093)
    );
    let pdf = fixture(
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] >>",
        &full,
    );
    let mut edit = MutableDocument::new(pdf2::Document::open(&pdf[..]).expect("opens"));
    let action = MovieAction {
        annotation: ObjectId::new(4, 0),
        operation: Some("Play".to_owned()),
    };
    edit.set_page_annotation_movie_action(0, 1, Some(&action))
        .expect("keeps action dictionary at the cap");
    let saved = edit.save_incremental().expect("saves");
    let reopened = pdf2::Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_movie_actions(0)
        .expect("reads action at the cap");
    assert_eq!(actions[1], Some(action.clone()));

    // S and Annotation plus 4094 extras: exactly 4096 entries; adding
    // /Operation would make 4097, so the write is refused.
    let grows = format!("<< /S /Movie /Annotation 4 0 R{} >>", extras(4094));
    let pdf = fixture(
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] >>",
        &grows,
    );
    let mut edit = MutableDocument::new(pdf2::Document::open(&pdf[..]).expect("opens"));
    let before = edit.save_incremental().expect("saves base");
    assert!(matches!(
        edit.set_page_annotation_movie_action(0, 1, Some(&action)),
        Err(Error::TooMany { .. })
    ));
    assert_eq!(before, edit.save_incremental().expect("saves unchanged"));

    // Already 4097 entries: refused before any update.
    let oversized = format!(
        "<< /S /Movie /Annotation 4 0 R /Operation /Pause{} >>",
        extras(4094)
    );
    let pdf = fixture(
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] >>",
        &oversized,
    );
    let mut edit = MutableDocument::new(pdf2::Document::open(&pdf[..]).expect("opens"));
    assert!(matches!(
        edit.set_page_annotation_movie_action(0, 1, Some(&action)),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn normal_movie_action_authoring_round_trips() {
    let pdf = fixture(
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /T (Clip) >>",
        "<< /S /URI /URI (https://old.example) >>",
    );
    let mut edit = MutableDocument::new(pdf2::Document::open(&pdf[..]).expect("opens"));
    let action = MovieAction {
        annotation: ObjectId::new(4, 0),
        operation: Some("Resume".to_owned()),
    };
    edit.set_page_annotation_movie_action(0, 1, Some(&action))
        .expect("sets movie action");
    let saved = edit.save_incremental().expect("saves");
    let reopened = pdf2::Document::open(&saved[..]).expect("reopens");
    let actions = reopened
        .page_annotation_movie_actions(0)
        .expect("reads saved actions");
    assert_eq!(actions[1], Some(action));
}
