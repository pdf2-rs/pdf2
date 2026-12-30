//! `/Sound` action reads and authoring (§12.6.4.14 Table 212, Table 294).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, Rect, SoundAction, Stream,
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

fn sound_stream_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Sound"));
    dict.insert("R", Object::Integer(8000));
    dict.insert("C", Object::Integer(1));
    dict.insert("B", Object::Integer(8));
    dict.insert("E", Object::name("Raw"));
    dict
}

fn edit_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 10 20 20] /Contents (Keep) >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [30 30 40 40] /Contents (Note) >>".to_owned(),
    ])
}

fn read_fixture(action: &str, sound_stream_body: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [10 10 20 20] /A {action} >>"),
        sound_stream_body.to_owned(),
    ])
}

#[test]
fn sound_action_round_trips_through_save_incremental() {
    let document = Document::open(edit_fixture()).expect("open");
    let mut edit = MutableDocument::new(document);
    let sound = edit.add_object(Object::Stream(Stream::new(
        sound_stream_dict(),
        vec![0_u8, 1, 2, 3],
    )));
    let action = SoundAction { sound, volume: 0.5 };
    edit.set_page_annotation_sound_action(0, 0, Some(&action))
        .expect("set sound action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_sound_actions(0)
            .expect("read sound actions"),
        vec![Some(action.clone()), None]
    );
    let annotation = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("annotation");
    let dict = annotation.as_dict().expect("annotation dict");
    assert!(dict.get(b"Contents").is_some());
    let written = dict.get(b"A").and_then(Object::as_dict).expect("action");
    assert_eq!(
        written.get(b"S").and_then(Object::as_name),
        Some(b"Sound".as_slice())
    );
}

#[test]
fn sound_action_clear_removes_only_a_and_preserves_keys() {
    let document = Document::open(edit_fixture()).expect("open");
    let mut edit = MutableDocument::new(document);
    let sound = edit.add_object(Object::Stream(Stream::new(sound_stream_dict(), Vec::new())));
    let action = SoundAction {
        sound,
        volume: -0.25,
    };
    edit.set_page_annotation_sound_action(0, 0, Some(&action))
        .expect("set sound action");
    edit.set_page_annotation_sound_action(0, 0, None)
        .expect("clear sound action");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_sound_actions(0)
            .expect("read sound actions"),
        vec![None, None]
    );
    let annotation = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("annotation");
    let dict = annotation.as_dict().expect("annotation dict");
    assert!(dict.get(b"A").is_none());
    assert!(dict.get(b"Contents").is_some());
}

#[test]
fn reader_maps_only_link_sound_actions_and_defaults_volume() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Sound /Sound 8 0 R >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://example) >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /A << /S /Sound /Sound 8 0 R >> >>"
            .to_owned(),
        "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
    ]);
    let document = Document::open(pdf).expect("open");
    let actions = document
        .page_annotation_sound_actions(0)
        .expect("sound actions");
    assert_eq!(
        actions,
        vec![
            Some(SoundAction {
                sound: ObjectId::new(8, 0),
                volume: 1.0,
            }),
            None,
            None,
            None,
        ]
    );
}

#[test]
fn reader_rejects_malformed_sound_actions() {
    let valid_stream =
        "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream";
    let cases = [
        ("<< /S /Sound /Sound 5 0 R /Volume 2 >>", valid_stream),
        ("<< /S /Sound /Sound 5 0 R /Volume (loud) >>", valid_stream),
        (
            "<< /S /Sound /Sound << /Type /Sound /R 8000 /C 1 /B 8 >> >>",
            valid_stream,
        ),
        (
            "<< /S /Sound /Sound 5 0 R >>",
            "<< /Type /Sound /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream",
        ),
        (
            "<< /S /Sound /Sound 5 0 R >>",
            "<< /Type /Sound /R 8000 /C 0 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream",
        ),
        ("<< /S /Sound /Sound 5 0 R >>", "<< /Type /Sound /R 8000 >>"),
    ];
    for (action, stream) in cases {
        let pdf = read_fixture(action, stream);
        let document = Document::open(pdf).expect("open");
        assert!(
            matches!(
                document.page_annotation_sound_actions(0),
                Err(Error::Malformed { .. })
            ),
            "action {action} with stream {stream} must be malformed"
        );
    }
}

#[test]
fn authoring_rejects_invalid_volume_ref_and_subtype_before_mutating() {
    let document = Document::open(edit_fixture()).expect("open");
    let mut edit = MutableDocument::new(document);
    let sound = edit.add_object(Object::Stream(Stream::new(sound_stream_dict(), Vec::new())));
    for volume in [f64::NAN, 1.5, -1.5] {
        let action = SoundAction { sound, volume };
        assert!(
            edit.set_page_annotation_sound_action(0, 0, Some(&action))
                .is_err()
        );
    }
    let missing = SoundAction {
        sound: ObjectId::new(99, 0),
        volume: 1.0,
    };
    assert!(
        edit.set_page_annotation_sound_action(0, 0, Some(&missing))
            .is_err()
    );
    let not_stream = SoundAction {
        sound: ObjectId::new(1, 0),
        volume: 1.0,
    };
    assert!(
        edit.set_page_annotation_sound_action(0, 0, Some(&not_stream))
            .is_err()
    );
    let mut bad_dict = sound_stream_dict();
    bad_dict.remove(b"R");
    let bad_stream = edit.add_object(Object::Stream(Stream::new(bad_dict, Vec::new())));
    let bad = SoundAction {
        sound: bad_stream,
        volume: 1.0,
    };
    assert!(
        edit.set_page_annotation_sound_action(0, 0, Some(&bad))
            .is_err()
    );
    let valid = SoundAction { sound, volume: 1.0 };
    assert!(
        edit.set_page_annotation_sound_action(0, 1, Some(&valid))
            .is_err()
    );
    assert!(
        edit.get_object(ObjectId::new(4, 0))
            .expect("annotation")
            .as_dict()
            .expect("dict")
            .get(b"A")
            .is_none()
    );
}

#[test]
fn clear_refuses_to_discard_a_non_sound_action() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [10 10 20 20] /A << /S /URI /URI (https://keep.example) >> >>"
            .to_owned(),
    ]);
    let document = Document::open(pdf).expect("open");
    let mut edit = MutableDocument::new(document);
    assert!(edit.set_page_annotation_sound_action(0, 0, None).is_err());
    let action = edit
        .get_object(ObjectId::new(4, 0))
        .expect("annotation")
        .as_dict()
        .expect("dict")
        .get(b"A")
        .and_then(Object::as_dict)
        .cloned()
        .expect("action");
    assert_eq!(
        action.get(b"S").and_then(Object::as_name),
        Some(b"URI".as_slice())
    );
}

#[test]
fn authoring_accepts_valid_bounds_and_rejects_non_link_target() {
    let document = Document::open(edit_fixture()).expect("open");
    let mut edit = MutableDocument::new(document);
    let sound = edit.add_object(Object::Stream(Stream::new(sound_stream_dict(), Vec::new())));
    for volume in [-1.0, 1.0] {
        let action = SoundAction { sound, volume };
        edit.set_page_annotation_sound_action(0, 0, Some(&action))
            .expect("boundary volume");
    }
    assert!(edit.set_page_annotation_sound_action(0, 1, None).is_err());
    let rect = Rect::new(0.0, 0.0, 1.0, 1.0);
    assert!(edit.add_link_annotation(0, rect, 0).is_ok());
}

#[test]
fn sound_stream_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let stream = format!(
        "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 0{extras} >>\nstream\n\nendstream"
    );
    let document =
        Document::open(read_fixture("<< /S /Sound /Sound 5 0 R >>", &stream)).expect("open");
    assert!(matches!(
        document.page_annotation_sound_actions(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn sound_action_dictionary_entries_are_capped() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let action = format!("<< /S /Sound /Sound 5 0 R{extras} >>");
    let stream = "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream";
    let document = Document::open(read_fixture(&action, stream)).expect("open");
    assert!(matches!(
        document.page_annotation_sound_actions(0),
        Err(Error::TooMany { .. })
    ));
}
