//! Trap network annotation reading and authoring (§12.5.6.21, Table 366/403).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, Rect, TrapNetAnnotation,
    TrapNetProperties,
};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

fn blank_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    ])
}

fn annotated(annotations: &[&str]) -> Document {
    let refs: Vec<String> = (0..annotations.len())
        .map(|index| format!("{} 0 R", index + 4))
        .collect();
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [{}] >>",
        refs.join(" ")
    );
    let mut objects: Vec<&str> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &page,
    ];
    objects.extend_from_slice(annotations);
    Document::open(&pdf(&objects)[..]).expect("opens")
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn font_dict(edit: &mut MutableDocument) -> ObjectId {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Font"));
    dict.insert("Subtype", Object::name("Type1"));
    dict.insert("BaseFont", Object::name("Helvetica"));
    edit.add_object(Object::Dictionary(dict))
}

#[test]
fn trapnet_annotations_read_entries_and_skip_others() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [1 2 7 8] \
         /LastModified (D:20240102030405Z) >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [10 20 30 40] \
         /Version [9 0 R] /AnnotStates [/On null /Off] /FontFauxing [9 0 R] >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [3 4 5 6] \
         /Version null /AnnotStates null /FontFauxing null >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [2 2 9 9] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 20 20] >>",
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let nets = document.trapnet_annotations(0).expect("trap nets read");
    assert_eq!(
        nets,
        vec![
            TrapNetAnnotation {
                id: Some(ObjectId::new(5, 0)),
                rect: Rect::new(1.0, 2.0, 7.0, 8.0),
                last_modified: Some(String::from("D:20240102030405Z")),
                version: Vec::new(),
                annot_states: Vec::new(),
                font_fauxing: Vec::new(),
            },
            TrapNetAnnotation {
                id: Some(ObjectId::new(6, 0)),
                rect: Rect::new(10.0, 20.0, 30.0, 40.0),
                last_modified: None,
                version: vec![ObjectId::new(9, 0)],
                annot_states: vec![Some(String::from("On")), None, Some(String::from("Off"))],
                font_fauxing: vec![ObjectId::new(9, 0)],
            },
            TrapNetAnnotation {
                id: Some(ObjectId::new(7, 0)),
                rect: Rect::new(3.0, 4.0, 5.0, 6.0),
                last_modified: None,
                version: Vec::new(),
                annot_states: Vec::new(),
                font_fauxing: Vec::new(),
            },
            TrapNetAnnotation {
                id: Some(ObjectId::new(8, 0)),
                rect: Rect::new(2.0, 2.0, 9.0, 9.0),
                last_modified: None,
                version: Vec::new(),
                annot_states: Vec::new(),
                font_fauxing: Vec::new(),
            },
        ]
    );
    assert!(document.trapnet_annotations(9).is_err());
}

#[test]
fn trapnet_annotations_ignore_other_subtypes_and_absent_annots() {
    let document = annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN /Crop >>",
    ]);
    assert_eq!(document.trapnet_annotations(0).expect("reads"), Vec::new());
    let plain = Document::open(&blank_pdf()[..]).expect("opens");
    assert_eq!(plain.trapnet_annotations(0).expect("reads"), Vec::new());
}

#[test]
fn trapnet_annotations_refuse_malformed_entries() {
    for annotation in [
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /LastModified 5 >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /LastModified (not-a-date) >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /Version 5 >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /Version [<< /A 1 >>] >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /AnnotStates /On >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /AnnotStates [5] >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /FontFauxing /Helv >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /FontFauxing [5] >>",
    ] {
        let document = annotated(&[annotation]);
        let result = document.trapnet_annotations(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{annotation}: {result:?}"
        );
    }
    let long_date = format!(
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /LastModified ({}) >>",
        "x".repeat(5000)
    );
    let long_state = format!(
        "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /AnnotStates [/{}] >>",
        "x".repeat(5000)
    );
    for annotation in [long_date.as_str(), long_state.as_str()] {
        let document = annotated(&[annotation]);
        let result = document.trapnet_annotations(0);
        assert!(
            matches!(result, Err(Error::TooMany { .. })),
            "{annotation}: {result:?}"
        );
    }
}

#[test]
fn trapnet_authoring_round_trips_updates_and_clears() {
    let mut edit = MutableDocument::new(Document::open(&blank_pdf()[..]).expect("opens"));
    let font = font_dict(&mut edit);
    let id = edit
        .add_trapnet_annotation(
            0,
            Rect::new(10.0, 20.0, 40.0, 30.0),
            &TrapNetProperties {
                last_modified: Some(String::from("D:20240102030405Z")),
                version: Vec::new(),
                annot_states: Vec::new(),
                font_fauxing: vec![font],
            },
        )
        .expect("adds trap net");
    let document = reopened(edit);
    let nets = document.trapnet_annotations(0).expect("reads");
    assert_eq!(
        nets,
        vec![TrapNetAnnotation {
            id: Some(id),
            rect: Rect::new(10.0, 20.0, 40.0, 30.0),
            last_modified: Some(String::from("D:20240102030405Z")),
            version: Vec::new(),
            annot_states: Vec::new(),
            font_fauxing: vec![font],
        }]
    );
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("trap net dictionary");
    };
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(b"Annot".as_slice())
    );
    assert_eq!(
        dict.get(b"Subtype").and_then(Object::as_name),
        Some(b"TrapNet".as_slice())
    );
    assert_eq!(
        dict.get(b"FontFauxing"),
        Some(&Object::Array(vec![Object::Reference(font)]))
    );

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_trapnet(
        0,
        0,
        Some(&TrapNetProperties {
            last_modified: None,
            version: vec![font],
            annot_states: vec![Some(String::from("On")), None],
            font_fauxing: vec![font],
        }),
    )
    .expect("updates trap net");
    let document = reopened(edit);
    let nets = document.trapnet_annotations(0).expect("reads");
    assert_eq!(nets[0].last_modified, None);
    assert_eq!(nets[0].version, vec![font]);
    assert_eq!(nets[0].annot_states, vec![Some(String::from("On")), None]);
    assert_eq!(nets[0].font_fauxing, vec![font]);
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("trap net dictionary");
    };
    assert!(!dict.contains_key(b"LastModified"), "old date is removed");

    let mut edit = MutableDocument::new(document);
    edit.clear_page_annotation_trapnet(0, 0)
        .expect("clears trap net");
    let document = reopened(edit);
    let nets = document.trapnet_annotations(0).expect("reads");
    assert_eq!(
        nets,
        vec![TrapNetAnnotation {
            id: Some(id),
            rect: Rect::new(10.0, 20.0, 40.0, 30.0),
            last_modified: None,
            version: Vec::new(),
            annot_states: Vec::new(),
            font_fauxing: Vec::new(),
        }]
    );
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("trap net dictionary");
    };
    for key in [
        b"LastModified".as_slice(),
        b"Version",
        b"AnnotStates",
        b"FontFauxing",
    ] {
        assert!(!dict.contains_key(key), "cleared key {key:?} is gone");
    }
    assert!(dict.contains_key(b"Rect"));
}

#[test]
fn trapnet_authoring_preserves_existing_annotations_and_unrelated_keys() {
    let mut edit = MutableDocument::new(annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Contents (keep) >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [1 2 3 4] /Contents (keep-net) \
         /LastModified (D:20200101000000Z) >>",
    ]));
    let id = edit
        .add_trapnet_annotation(
            0,
            Rect::new(50.0, 50.0, 80.0, 60.0),
            &TrapNetProperties::default(),
        )
        .expect("adds trap net");
    let document = reopened(edit);
    let all = document.page_annotation_details(0).expect("annotations");
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].subtype, "Square");
    assert_eq!(all[1].subtype, "TrapNet");
    assert_eq!(all[2].subtype, "TrapNet");
    assert_eq!(all[2].id, Some(id));

    let mut edit = MutableDocument::new(document);
    edit.clear_page_annotation_trapnet(0, 1)
        .expect("clears existing trap net");
    let document = reopened(edit);
    let Object::Dictionary(dict) = document.get_object(ObjectId::new(5, 0)).expect("object") else {
        panic!("trap net dictionary");
    };
    assert_eq!(
        dict.get(b"Contents")
            .and_then(Object::as_string)
            .map(|text| text.text_value()),
        Some(String::from("keep-net"))
    );
    assert!(!dict.contains_key(b"LastModified"));
    let nets = document.trapnet_annotations(0).expect("reads");
    assert_eq!(nets.len(), 2);
    assert!(nets[0].last_modified.is_none());
}

#[test]
fn trapnet_authoring_validates_before_mutating_and_targets_only_trapnets() {
    let mut edit = MutableDocument::new(annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /TrapNet /Rect [10 20 90 50] >>",
    ]));
    let font = font_dict(&mut edit);
    let non_font = edit.add_object(Object::Integer(1));
    let missing = ObjectId::new(99, 0);
    let baseline = edit.changes().len();

    assert!(edit.clear_page_annotation_trapnet(0, 0).is_err());
    assert!(edit.clear_page_annotation_trapnet(0, 9).is_err());
    assert!(
        edit.set_page_annotation_trapnet(0, 0, Some(&TrapNetProperties::default()))
            .is_err()
    );
    assert_eq!(edit.changes().len(), baseline, "refusals left no changes");

    for properties in [
        TrapNetProperties {
            last_modified: Some(String::from("not-a-date")),
            ..TrapNetProperties::default()
        },
        TrapNetProperties {
            last_modified: Some("D:20240101000000Z".to_string() + &"x".repeat(64)),
            ..TrapNetProperties::default()
        },
        TrapNetProperties {
            version: vec![missing],
            ..TrapNetProperties::default()
        },
        TrapNetProperties {
            annot_states: vec![Some(String::new())],
            ..TrapNetProperties::default()
        },
        TrapNetProperties {
            annot_states: vec![Some(String::from("bad\nstate"))],
            ..TrapNetProperties::default()
        },
        TrapNetProperties {
            annot_states: vec![Some("x".repeat(5000))],
            ..TrapNetProperties::default()
        },
        TrapNetProperties {
            font_fauxing: vec![font, non_font],
            ..TrapNetProperties::default()
        },
        TrapNetProperties {
            font_fauxing: vec![missing],
            ..TrapNetProperties::default()
        },
    ] {
        assert!(
            edit.add_trapnet_annotation(0, Rect::new(0.0, 0.0, 10.0, 10.0), &properties)
                .is_err(),
            "{properties:?} refused"
        );
        assert!(
            edit.set_page_annotation_trapnet(0, 1, Some(&properties))
                .is_err(),
            "{properties:?} refused on update"
        );
    }
    assert!(
        edit.add_trapnet_annotation(
            0,
            Rect::new(0.0, 0.0, 0.0, 10.0),
            &TrapNetProperties::default()
        )
        .is_err()
    );
    assert!(
        edit.add_trapnet_annotation(
            9,
            Rect::new(0.0, 0.0, 10.0, 10.0),
            &TrapNetProperties::default()
        )
        .is_err()
    );
    assert!(
        edit.set_page_annotation_trapnet(0, 9, None).is_err(),
        "out-of-range annotation is refused"
    );
    assert_eq!(edit.changes().len(), baseline, "refusals left no changes");
}
