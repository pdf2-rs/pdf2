//! Printer's mark annotation reading and authoring (§12.5.6.20, §14.11.3).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, PrinterMarkAnnotation, Rect,
    Stream,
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

fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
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

fn appearance_stream(edit: &mut MutableDocument) -> ObjectId {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("XObject"));
    dict.insert("Subtype", Object::name("Form"));
    dict.insert(
        "BBox",
        Object::array([0.0, 0.0, 20.0, 10.0].map(Object::Real)),
    );
    edit.add_object(Object::Stream(Stream::new(
        dict,
        b"0 0 0 rg 0 0 20 10 re f\n".to_vec(),
    )))
}

#[test]
fn printer_mark_annotations_read_mn_rect_and_appearance_and_skip_others() {
    let appearance = stream("0 0 1 rg 0 0 4 4 re f\n");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /MN 5 >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [1 2 7 8] /MN /Crop >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [10 20 30 40] /MN (Registration) \
         /AP << /N 10 0 R >> /Contents (colors) >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 20 20] /Name /Approved >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [3 4 5 6] >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [2 2 9 9] /MN null /AP null >>",
        &appearance,
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let marks = document
        .printer_mark_annotations(0)
        .expect("printer marks read");
    assert_eq!(
        marks,
        vec![
            PrinterMarkAnnotation {
                id: Some(ObjectId::new(5, 0)),
                rect: Rect::new(1.0, 2.0, 7.0, 8.0),
                name: Some(String::from("Crop")),
                has_appearance: false,
                appearance: None,
            },
            PrinterMarkAnnotation {
                id: Some(ObjectId::new(6, 0)),
                rect: Rect::new(10.0, 20.0, 30.0, 40.0),
                name: Some(String::from("Registration")),
                has_appearance: true,
                appearance: Some(ObjectId::new(10, 0)),
            },
            PrinterMarkAnnotation {
                id: Some(ObjectId::new(8, 0)),
                rect: Rect::new(3.0, 4.0, 5.0, 6.0),
                name: None,
                has_appearance: false,
                appearance: None,
            },
            PrinterMarkAnnotation {
                id: Some(ObjectId::new(9, 0)),
                rect: Rect::new(2.0, 2.0, 9.0, 9.0),
                name: None,
                has_appearance: false,
                appearance: None,
            },
        ]
    );
    assert!(document.printer_mark_annotations(9).is_err());
}

#[test]
fn printer_mark_annotations_ignore_other_subtypes_and_absent_annots() {
    let document = annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Stamp /Rect [0 0 10 10] >>",
    ]);
    assert_eq!(
        document.printer_mark_annotations(0).expect("reads"),
        Vec::new()
    );
    let plain = Document::open(&blank_pdf()[..]).expect("opens");
    assert_eq!(
        plain.printer_mark_annotations(0).expect("reads"),
        Vec::new()
    );
}

#[test]
fn printer_mark_annotations_refuse_malformed_types_and_overlong_names() {
    for annotation in [
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN 5 >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN [1 2] >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN true >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN /Crop /AP [1 2] >>",
    ] {
        let document = annotated(&[annotation]);
        let result = document.printer_mark_annotations(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "{annotation}: {result:?}"
        );
    }
    let long_string = format!(
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN ({}) >>",
        "x".repeat(5000)
    );
    let long_name = format!(
        "<< /Type /Annot /Subtype /PrinterMark /Rect [0 0 10 10] /MN /{} >>",
        "x".repeat(5000)
    );
    for annotation in [long_string.as_str(), long_name.as_str()] {
        let document = annotated(&[annotation]);
        let result = document.printer_mark_annotations(0);
        assert!(
            matches!(result, Err(Error::TooMany { .. })),
            "{annotation}: {result:?}"
        );
    }
}

#[test]
fn printer_mark_authoring_round_trips_add_update_clear_and_preserves_others() {
    let mut edit = MutableDocument::new(Document::open(&blank_pdf()[..]).expect("opens"));
    let appearance = appearance_stream(&mut edit);
    let id = edit
        .add_printer_mark_annotation(
            0,
            Rect::new(10.0, 20.0, 40.0, 30.0),
            "Crop",
            Some(appearance),
            Some("corner marks"),
        )
        .expect("adds mark");
    let document = reopened(edit);
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(
        marks,
        vec![PrinterMarkAnnotation {
            id: Some(id),
            rect: Rect::new(10.0, 20.0, 40.0, 30.0),
            name: Some(String::from("Crop")),
            has_appearance: true,
            appearance: Some(appearance),
        }]
    );
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("printer mark dictionary");
    };
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(b"Annot".as_slice())
    );
    assert_eq!(
        dict.get(b"Subtype").and_then(Object::as_name),
        Some(b"PrinterMark".as_slice())
    );
    assert_eq!(
        dict.get(b"MN").and_then(Object::as_name),
        Some(b"Crop".as_slice())
    );
    assert_eq!(
        dict.get(b"Contents")
            .and_then(Object::as_string)
            .map(|text| text.text_value()),
        Some(String::from("corner marks"))
    );
    assert!(dict.contains_key(b"AP"), "optional /AP is written");

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_printer_mark_name(0, 0, Some("Registration"))
        .expect("updates name");
    let document = reopened(edit);
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(marks[0].name.as_deref(), Some("Registration"));
    assert_eq!(marks[0].appearance, Some(appearance));
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("printer mark dictionary");
    };
    assert_eq!(
        dict.get(b"MN").and_then(Object::as_name),
        Some(b"Registration".as_slice())
    );
    assert!(dict.contains_key(b"AP"), "appearance survives name update");
    assert_eq!(
        dict.get(b"Contents")
            .and_then(Object::as_string)
            .map(|text| text.text_value()),
        Some(String::from("corner marks"))
    );

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_printer_mark_name(0, 0, None)
        .expect("clears name");
    let document = reopened(edit);
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(marks[0].name, None);
    assert_eq!(marks[0].appearance, Some(appearance));
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("printer mark dictionary");
    };
    assert!(!dict.contains_key(b"MN"), "cleared /MN is removed");
    assert!(dict.contains_key(b"AP"), "appearance survives clear");
    assert!(
        dict.contains_key(b"Contents"),
        "unrelated keys survive clear"
    );
}

#[test]
fn printer_mark_authoring_preserves_existing_annotations() {
    let mut edit = MutableDocument::new(annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Contents (keep) >>",
        "<< /Type /Annot /Subtype /Text /Rect [1 1 20 20] /Contents (note) >>",
    ]));
    let id = edit
        .add_printer_mark_annotation(0, Rect::new(50.0, 50.0, 80.0, 60.0), "ColorBar", None, None)
        .expect("adds mark");
    let document = reopened(edit);
    let all = document.page_annotation_details(0).expect("annotations");
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].subtype, "Square");
    assert_eq!(all[1].subtype, "Text");
    assert_eq!(all[2].subtype, "PrinterMark");
    assert_eq!(all[2].id, Some(id));
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(
        marks,
        vec![PrinterMarkAnnotation {
            id: Some(id),
            rect: Rect::new(50.0, 50.0, 80.0, 60.0),
            name: Some(String::from("ColorBar")),
            has_appearance: false,
            appearance: None,
        }]
    );
}

#[test]
fn printer_mark_authoring_validates_before_mutating_and_targets_only_printer_marks() {
    let mut edit = MutableDocument::new(annotated(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /PrinterMark /Rect [10 20 90 50] /MN /Crop >>",
    ]));
    assert!(
        edit.set_page_annotation_printer_mark_name(0, 0, Some("Crop"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_printer_mark_name(0, 9, Some("Crop"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_printer_mark_name(0, 9, None)
            .is_err()
    );
    assert!(edit.changes().is_empty(), "refusals left no changes");

    for name in ["", "bad\nname", "bad\u{7f}name", &"x".repeat(65)] {
        assert!(
            edit.set_page_annotation_printer_mark_name(0, 1, Some(name))
                .is_err(),
            "name {name:?} refused"
        );
        assert!(
            edit.add_printer_mark_annotation(0, Rect::new(0.0, 0.0, 10.0, 10.0), name, None, None)
                .is_err(),
            "name {name:?} refused on add"
        );
    }
    assert!(
        edit.add_printer_mark_annotation(0, Rect::new(0.0, 0.0, 0.0, 10.0), "Crop", None, None)
            .is_err()
    );
    assert!(
        edit.add_printer_mark_annotation(
            0,
            Rect::new(0.0, 0.0, 10.0, 10.0),
            "Crop",
            Some(ObjectId::new(2, 0)),
            None,
        )
        .is_err(),
        "non-stream appearance is refused"
    );
    assert!(
        edit.add_printer_mark_annotation(9, Rect::new(0.0, 0.0, 10.0, 10.0), "Crop", None, None,)
            .is_err()
    );
    assert!(edit.changes().is_empty(), "refusals left no changes");

    let longest = "x".repeat(64);
    edit.set_page_annotation_printer_mark_name(0, 1, Some(&longest))
        .expect("64-byte name accepted");
    let document = reopened(edit);
    let marks = document.printer_mark_annotations(0).expect("reads");
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].name.as_deref(), Some(longest.as_str()));
}
