//! Library tests for Sound annotation reading and authoring (§12.5.6.16,
//! Table 189).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, Rect, SoundAnnotation, Stream,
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

fn blank_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn blank_edit() -> MutableDocument {
    MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf opens"))
}

fn sound_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Sound /Rect [10 20 110 90] /Sound 7 0 R \
         /Name /Speaker /T (Alert) /Contents (Click here) /F 4 >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [120 120 140 140] /T (skip) >>".into(),
        "<< /Type /Annot /Subtype /Sound /Rect [150 150 250 220] /Sound 7 0 R \
         /Name null /T null /Contents null >>"
            .into(),
        "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream".into(),
    ])
}

#[test]
fn reads_sound_annotations_in_annots_order() {
    let doc = Document::open(sound_fixture()).expect("opens");
    let sounds = doc.sound_annotations(0).expect("sound annotations");
    assert_eq!(sounds.len(), 2);
    assert_eq!(sounds[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(sounds[0].rect, Rect::new(10.0, 20.0, 110.0, 90.0));
    assert_eq!(sounds[0].sound, ObjectId::new(7, 0));
    assert_eq!(sounds[0].name.as_deref(), Some("Speaker"));
    assert_eq!(sounds[0].title.as_deref(), Some("Alert"));
    assert_eq!(sounds[0].contents.as_deref(), Some("Click here"));
    assert_eq!(sounds[0].flags, 4);

    assert_eq!(sounds[1].id, Some(ObjectId::new(6, 0)));
    assert_eq!(sounds[1].rect, Rect::new(150.0, 150.0, 250.0, 220.0));
    assert_eq!(sounds[1].sound, ObjectId::new(7, 0));
    assert_eq!(sounds[1].name, None);
    assert_eq!(sounds[1].title, None);
    assert_eq!(sounds[1].contents, None);
    assert_eq!(sounds[1].flags, 0);
}

#[test]
fn authored_sound_annotation_round_trips() {
    let mut edit = blank_edit();
    let sound = edit.add_object(Object::Stream(Stream::new(
        sound_stream_dict(),
        vec![0_u8, 1, 2, 3],
    )));
    let id = edit
        .add_sound_annotation(
            0,
            Rect::new(10.0, 20.0, 110.0, 90.0),
            sound,
            Some("Mic"),
            Some("Alert"),
            Some("Play sound"),
        )
        .expect("add sound");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let sounds = document.sound_annotations(0).expect("read sounds");
    assert_eq!(
        sounds,
        vec![SoundAnnotation {
            id: Some(id),
            rect: Rect::new(10.0, 20.0, 110.0, 90.0),
            sound,
            name: Some("Mic".into()),
            title: Some("Alert".into()),
            contents: Some("Play sound".into()),
            flags: 0,
        }]
    );
    let dict = document
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("annotation dictionary");
    assert_eq!(
        dict.get(b"Subtype").and_then(Object::as_name),
        Some(&b"Sound"[..])
    );
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(&b"Annot"[..])
    );
    assert_eq!(dict.get(b"F").and_then(Object::as_integer), Some(0));
    assert_eq!(
        dict.get(b"Sound").and_then(Object::as_reference),
        Some(sound)
    );
    assert_eq!(
        dict.get(b"Name").and_then(Object::as_name),
        Some(&b"Mic"[..])
    );
    assert!(
        !dict.contains_key(b"AP"),
        "sound annotations need no appearance"
    );
}

#[test]
fn sound_setters_round_trip_clear_and_preserve_other_keys() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Sound /Rect [10 20 110 90] /Sound 5 0 R \
         /Name /Speaker /T (Old) /Contents (Old body) /F 4 /NM (unique) /Custom 7 >>"
            .into(),
        "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(pdf).expect("opens"));
    let replacement = edit.add_object(Object::Stream(Stream::new(sound_stream_dict(), Vec::new())));
    edit.set_sound_annotation_name(0, 0, Some("Mic"))
        .expect("set name");
    edit.set_sound_annotation_sound(0, 0, replacement)
        .expect("set sound");
    edit.set_sound_annotation_title(0, 0, Some("New"))
        .expect("set title");
    edit.set_sound_annotation_contents(0, 0, None)
        .expect("clear contents");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    let sounds = document.sound_annotations(0).expect("read sounds");
    assert_eq!(sounds.len(), 1);
    assert_eq!(sounds[0].name.as_deref(), Some("Mic"));
    assert_eq!(sounds[0].sound, replacement);
    assert_eq!(sounds[0].title.as_deref(), Some("New"));
    assert_eq!(sounds[0].contents, None);
    assert_eq!(sounds[0].flags, 4);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_sound_annotation_name(0, 0, None)
        .expect("clear name");
    edit.set_sound_annotation_title(0, 0, None)
        .expect("clear title");
    let saved = edit.save_incremental().expect("save2");
    let document = Document::open(&saved[..]).expect("reopen2");
    let sounds = document.sound_annotations(0).expect("read sounds");
    assert_eq!(sounds[0].name, None);
    assert_eq!(sounds[0].title, None);
    let id = sounds[0].id.expect("indirect");
    let dict = document
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(!dict.contains_key(b"Name"), "cleared /Name removed");
    assert!(!dict.contains_key(b"T"), "cleared /T removed");
    assert!(!dict.contains_key(b"Contents"), "cleared /Contents removed");
    assert!(dict.contains_key(b"NM"));
    assert!(dict.contains_key(b"Custom"));
}

#[test]
fn malformed_sound_entries_are_rejected() {
    let stream = "<< /Type /Sound /R 8000 /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream";
    let cases = [
        "/Rect [10 20 110 90]",
        "/Rect [10 20 110 90] /Sound << /Type /Sound /R 8000 /C 1 /B 8 >>",
        "/Rect [10 20 110 90] /Sound 4 0 R",
        "/Rect [10 20 110 90] /Sound 9 0 R",
        "/Rect [10 20 110 90] /Sound 5 0 R /Name 5",
        "/Rect [10 20 110 90] /Sound 5 0 R /Name /Boom",
        "/Rect [10 20 110 90] /Sound 5 0 R /T 5",
        "/Rect [10 20 110 90] /Sound 5 0 R /Contents [1]",
        "/Rect [10 20 110 90] /Sound 5 0 R /F (yes)",
        "/Rect [10 20 30] /Sound 5 0 R",
    ];
    for suffix in cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Annots [4 0 R 5 0 R 6 0 R] >>"
                .into(),
            format!("<< /Type /Annot /Subtype /Sound {suffix} >>"),
            stream.into(),
            "<< /Type /Sound /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream".into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.sound_annotations(0).is_err(),
            "suffix {suffix} must be refused"
        );
    }
    let invalid_streams = [
        "<< /Type /Sound /C 1 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 /C 0 /B 8 /E /Raw /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sound /R 8000 >>",
        "<< /Type /NotSound /R 8000 /C 1 /B 8 >>",
    ];
    for bad in invalid_streams {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Annots [4 0 R] >>"
                .into(),
            "<< /Type /Annot /Subtype /Sound /Rect [10 20 110 90] /Sound 5 0 R >>".into(),
            bad.into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(matches!(
            doc.sound_annotations(0),
            Err(Error::Malformed { .. })
        ));
    }
    let long = "a".repeat(4097);
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Sound /Rect [10 20 110 90] /Sound 5 0 R /T ({long}) >>"),
        stream.into(),
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert!(matches!(
        doc.sound_annotations(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn invalid_sound_authoring_is_rejected_without_changes() {
    let mut edit = blank_edit();
    let sound = edit.add_object(Object::Stream(Stream::new(sound_stream_dict(), Vec::new())));
    assert!(
        edit.add_sound_annotation(
            0,
            Rect {
                x0: f64::NAN,
                y0: 0.0,
                x1: 10.0,
                y1: 10.0,
            },
            sound,
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(
        edit.add_sound_annotation(
            0,
            Rect::new(10.0, 10.0, 10.0, 20.0),
            sound,
            None,
            None,
            None
        )
        .is_err()
    );
    let missing = ObjectId::new(99, 0);
    assert!(
        edit.add_sound_annotation(
            0,
            Rect::new(10.0, 10.0, 20.0, 20.0),
            missing,
            None,
            None,
            None,
        )
        .is_err()
    );
    let mut bad_dict = sound_stream_dict();
    bad_dict.remove(b"R");
    let bad_stream = edit.add_object(Object::Stream(Stream::new(bad_dict, Vec::new())));
    let before = edit.changes().len();
    let next = edit.next_object();
    let rect = Rect::new(10.0, 10.0, 20.0, 20.0);
    assert!(
        edit.add_sound_annotation(0, rect, bad_stream, None, None, None)
            .is_err()
    );
    assert!(
        edit.add_sound_annotation(0, rect, sound, Some("Other"), None, None)
            .is_err()
    );
    let long = "x".repeat(4097);
    assert!(matches!(
        edit.add_sound_annotation(0, rect, sound, None, Some(&long), None),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        edit.add_sound_annotation(0, rect, sound, None, None, Some(&long)),
        Err(Error::TooMany { .. })
    ));
    assert!(
        edit.add_sound_annotation(7, rect, sound, None, None, None)
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "refusals add no objects");
    assert_eq!(edit.next_object(), next, "refusals consume no object ids");

    let mut edit = blank_edit();
    edit.add_highlight_annotation(0, Rect::new(10.0, 10.0, 60.0, 40.0), [1.0, 0.0, 0.0], None)
        .expect("highlight");
    let before = edit.changes().len();
    assert!(edit.set_sound_annotation_name(0, 0, Some("Mic")).is_err());
    assert!(edit.set_sound_annotation_title(0, 0, Some("T")).is_err());
    assert!(edit.set_sound_annotation_contents(0, 0, Some("C")).is_err());
    assert!(
        edit.set_sound_annotation_sound(0, 0, ObjectId::new(4, 0))
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "non-Sound edit refused");
}
