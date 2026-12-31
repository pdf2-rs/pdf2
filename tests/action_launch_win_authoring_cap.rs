//! Entry caps when authoring `/Launch` action `/Win` platform dictionaries
//! (§12.6.4.6, Tables 207 and 208).

use pdf2::{
    Dictionary, Document, Error, LaunchWinDetail, LaunchWinOperation, MutableDocument, Object,
    ObjectId,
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

fn link_pdf(action: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << {action} >> >>"),
    ])
}

fn fillers(count: usize) -> String {
    let mut entries = String::new();
    for index in 0..count {
        entries.push_str(&format!(" /K{index} 0"));
    }
    entries
}

fn detail(file: &str) -> LaunchWinDetail {
    LaunchWinDetail {
        file: file.to_owned(),
        directory: None,
        operation: None,
        parameters: None,
    }
}

fn action_of(document: &Document) -> Dictionary {
    document
        .get_object(ObjectId::new(4, 0))
        .expect("link")
        .as_dict()
        .expect("link dict")
        .get(b"A")
        .and_then(Object::as_dict)
        .cloned()
        .expect("action dict")
}

fn win_of(action: &Dictionary) -> Dictionary {
    action
        .get(b"Win")
        .and_then(Object::as_dict)
        .cloned()
        .expect("/Win")
}

#[test]
fn authoring_rejects_action_growing_past_entry_cap() {
    let action = format!("/S /Launch{}", fillers(4095));
    let pdf = link_pdf(&action);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    assert_eq!(
        edit.set_page_annotation_launch_win_detail(0, 0, Some(&detail("app.exe"))),
        Err(Error::TooMany {
            what: "a /Launch action dictionary's entries",
            limit: 4096,
        })
    );

    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let action = action_of(&reopened);
    assert_eq!(action.entries().len(), 4096);
    assert!(action.get(b"Win").is_none());
    assert_eq!(
        reopened
            .page_annotation_launch_win_details(0)
            .expect("reads unchanged"),
        vec![None]
    );
}

#[test]
fn authoring_rejects_win_dictionary_growing_past_entry_cap() {
    let action = format!("/S /Launch /Win << {} >>", fillers(4096));
    let pdf = link_pdf(&action);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    assert_eq!(
        edit.set_page_annotation_launch_win_detail(0, 0, Some(&detail("app.exe"))),
        Err(Error::TooMany {
            what: "a /Launch action /Win dictionary's entries",
            limit: 4096,
        })
    );

    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let action = action_of(&reopened);
    assert_eq!(action.entries().len(), 2);
    let win = win_of(&action);
    assert_eq!(win.entries().len(), 4096);
    assert!(win.get(b"F").is_none());
}

#[test]
fn authoring_accepts_resulting_action_and_win_at_entry_cap() {
    // A full action that already carries /Win does not grow.
    let action = format!("/S /Launch{} /Win << /F (old.exe) >>", fillers(4094));
    let pdf = link_pdf(&action);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    edit.set_page_annotation_launch_win_detail(0, 0, Some(&detail("new.exe")))
        .expect("writes at action cap");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let action = action_of(&reopened);
    assert_eq!(action.entries().len(), 4096);
    assert_eq!(
        win_of(&action)
            .get(b"F")
            .and_then(|value| value.as_string())
            .map(|value| value.text_value()),
        Some("new.exe".to_owned())
    );

    // A /Win dictionary one entry short of the cap accepts the inserted /F.
    let action = format!("/S /Launch /Win << {} >>", fillers(4095));
    let pdf = link_pdf(&action);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    edit.set_page_annotation_launch_win_detail(0, 0, Some(&detail("new.exe")))
        .expect("writes at win cap");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_launch_win_details(0)
            .expect("reads"),
        vec![Some(detail("new.exe"))]
    );
    assert_eq!(win_of(&action_of(&reopened)).entries().len(), 4096);
}

#[test]
fn authoring_round_trips_win_detail() {
    let pdf = link_pdf("/S /Launch /F (app.exe)");
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let detail = LaunchWinDetail {
        file: r"C:\Tools\new.exe".to_owned(),
        directory: Some(r"C:\New".to_owned()),
        operation: Some(LaunchWinOperation::Print),
        parameters: Some("/q".to_owned()),
    };
    edit.set_page_annotation_launch_win_detail(0, 0, Some(&detail))
        .expect("writes action");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_launch_win_details(0)
            .expect("reads"),
        vec![Some(detail)]
    );
}
