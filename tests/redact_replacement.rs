use pdf2::{Dictionary, Document, MutableDocument, Object, ObjectId, RedactReplacement, Stream};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn object_stream(entries: &str, content: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

fn form_stream() -> String {
    object_stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
        "0 0 1 rg\n",
    )
}

fn page_with_annots(annots: &str) -> String {
    format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots {annots} >>")
}

fn handcrafted_pdf() -> Vec<u8> {
    pdf(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        page_with_annots("[4 0 R 5 0 R 6 0 R 7 0 R 8 0 R]"),
        String::from(
            "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /Contents (keep) \
             /OverlayText (REDACTED) /DA (/Helv 12 Tf 0 g) >>",
        ),
        String::from("<< /Type /Annot /Subtype /Redact /Rect [10 40 60 60] /RO 9 0 R >>"),
        String::from("<< /Type /Annot /Subtype /Square /Rect [70 10 90 30] >>"),
        String::from("<< /Type /Annot /Subtype /Redact /Rect [10 70 60 90] /RO null >>"),
        String::from("<< /Type /Annot /Subtype /Redact /Rect [10 75 60 95] /RO 10 0 R >>"),
        form_stream(),
        String::from("null"),
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn redact_replacement_reads_and_round_trips() {
    let document = Document::open(handcrafted_pdf()).expect("opens");
    let form_id = ObjectId::new(9, 0);
    assert_eq!(
        document.redact_replacements(0).expect("reads"),
        vec![
            RedactReplacement {
                annotation_index: 0,
                form: None,
            },
            RedactReplacement {
                annotation_index: 1,
                form: Some(form_id),
            },
            RedactReplacement {
                annotation_index: 3,
                form: None,
            },
            RedactReplacement {
                annotation_index: 4,
                form: None,
            },
        ]
    );
    assert_eq!(
        document.redact_replacement_appearances(0).expect("reads"),
        vec![None, Some(form_id), None, None]
    );

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_redact_replacement(0, 0, Some(form_id))
        .expect("sets replacement");
    let document = reopened(edit);
    assert_eq!(
        document.redact_replacement_appearances(0).expect("reads"),
        vec![Some(form_id), Some(form_id), None, None]
    );
    let Object::Dictionary(dict) = document.get_object(ObjectId::new(4, 0)).expect("object") else {
        panic!("annotation dictionary");
    };
    assert_eq!(dict.get(b"RO"), Some(&Object::Reference(form_id)));
    assert!(dict.get(b"Contents").is_some(), "unrelated key preserved");
    assert!(dict.get(b"OverlayText").is_some(), "overlay key preserved");
    assert!(dict.get(b"DA").is_some(), "default appearance preserved");

    let mut edit = MutableDocument::new(document);
    edit.clear_page_annotation_redact_replacement(0, 1)
        .expect("clears replacement");
    let document = reopened(edit);
    assert_eq!(
        document.redact_replacement_appearances(0).expect("reads"),
        vec![Some(form_id), None, None, None]
    );
    let Object::Dictionary(dict) = document.get_object(ObjectId::new(5, 0)).expect("object") else {
        panic!("annotation dictionary");
    };
    assert!(dict.get(b"RO").is_none(), "/RO removed");

    let mut edit = MutableDocument::new(document);
    let mut form_dict = Dictionary::new();
    form_dict.insert("Type", Object::name("XObject"));
    form_dict.insert("Subtype", Object::name("Form"));
    form_dict.insert(
        "BBox",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(10),
            Object::Integer(10),
        ]),
    );
    let new_form = edit.add_object(Object::Stream(Stream::new(form_dict, b"0 g\n".to_vec())));
    edit.set_page_annotation_redact_replacement(0, 3, Some(new_form))
        .expect("sets new form");
    edit.set_page_annotation_redact_replacement(0, 4, None)
        .expect("removes null entry");
    let document = reopened(edit);
    assert_eq!(
        document.redact_replacements(0).expect("reads"),
        vec![
            RedactReplacement {
                annotation_index: 0,
                form: Some(form_id),
            },
            RedactReplacement {
                annotation_index: 1,
                form: None,
            },
            RedactReplacement {
                annotation_index: 3,
                form: Some(new_form),
            },
            RedactReplacement {
                annotation_index: 4,
                form: None,
            },
        ]
    );
}

#[test]
fn redact_replacement_rejects_malformed_ro_on_read() {
    let form_id = ObjectId::new(5, 0);
    let valid = || {
        pdf(&[
            String::from("<< /Type /Catalog /Pages 2 0 R >>"),
            String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            page_with_annots("[4 0 R]"),
            String::from("<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /RO 5 0 R >>"),
            form_stream(),
        ])
    };
    let document = Document::open(valid()).expect("opens");
    assert_eq!(
        document.redact_replacement_appearances(0).expect("reads"),
        vec![Some(form_id)]
    );

    let with_extra = |annot_ro: &str, extra: &[String]| {
        let mut objects = vec![
            String::from("<< /Type /Catalog /Pages 2 0 R >>"),
            String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            page_with_annots("[4 0 R]"),
            format!("<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] {annot_ro} >>"),
        ];
        objects.extend_from_slice(extra);
        pdf(&objects)
    };
    let bad = [
        with_extra("/RO << /Subtype /Form >>", &[]),
        with_extra("/RO (text)", &[]),
        with_extra("/RO [1 2]", &[]),
        with_extra(
            "/RO 5 0 R",
            &[String::from("<< /Type /XObject /Subtype /Form >>")],
        ),
        with_extra(
            "/RO 5 0 R",
            &[object_stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1",
                "x",
            )],
        ),
        with_extra(
            "/RO 5 0 R",
            &[object_stream("/Type /XObject /BBox [0 0 10 10]", "0 g\n")],
        ),
        with_extra("/RO 99 0 R", &[]),
    ];
    for (index, bytes) in bad.iter().enumerate() {
        let document = Document::open(bytes.clone()).expect("opens");
        assert!(
            document.redact_replacements(0).is_err(),
            "case {index} should be refused"
        );
        assert!(
            document.redact_replacement_appearances(0).is_err(),
            "case {index} should be refused"
        );
    }

    let indirect_subtype = pdf(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        page_with_annots("[4 0 R]"),
        String::from("<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /RO 5 0 R >>"),
        object_stream("/Type /XObject /Subtype 6 0 R /BBox [0 0 10 10]", "0 g\n"),
        String::from("/Form"),
    ]);
    let document = Document::open(indirect_subtype).expect("opens");
    assert_eq!(
        document.redact_replacement_appearances(0).expect("reads"),
        vec![Some(ObjectId::new(5, 0))]
    );

    let other_subtype = pdf(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        page_with_annots("[4 0 R]"),
        String::from("<< /Type /Annot /Subtype /Square /Rect [10 10 60 30] /RO 5 0 R >>"),
        String::from("<< /Type /XObject /Subtype /Form >>"),
    ]);
    let document = Document::open(other_subtype).expect("opens");
    assert!(document.redact_replacements(0).expect("reads").is_empty());
}

#[test]
fn redact_replacement_authoring_validates_atomically() {
    let form_id = ObjectId::new(6, 0);
    let second_form_id = ObjectId::new(11, 0);
    let pdf = pdf(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        page_with_annots("[4 0 R 5 0 R]"),
        String::from("<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /RO 6 0 R >>"),
        String::from("<< /Type /Annot /Subtype /Square /Rect [70 10 90 30] >>"),
        form_stream(),
        object_stream("/Type /XObject /Subtype /Image /Width 1 /Height 1", "x"),
        String::from("<< /Type /XObject /Subtype /Form >>"),
        object_stream("/Type /XObject /BBox [0 0 10 10]", "0 g\n"),
        String::from("null"),
        form_stream(),
    ]);
    let mut edit = MutableDocument::new(Document::open(pdf).expect("opens"));
    let refusals = [
        edit.set_page_annotation_redact_replacement(0, 1, Some(form_id)),
        edit.clear_page_annotation_redact_replacement(0, 1),
        edit.set_page_annotation_redact_replacement(0, 2, Some(form_id)),
        edit.clear_page_annotation_redact_replacement(0, 2),
        edit.set_page_annotation_redact_replacement(1, 0, Some(form_id)),
        edit.set_page_annotation_redact_replacement(0, 0, Some(ObjectId::new(7, 0))),
        edit.set_page_annotation_redact_replacement(0, 0, Some(ObjectId::new(8, 0))),
        edit.set_page_annotation_redact_replacement(0, 0, Some(ObjectId::new(9, 0))),
        edit.set_page_annotation_redact_replacement(0, 0, Some(ObjectId::new(10, 0))),
        edit.set_page_annotation_redact_replacement(0, 0, Some(ObjectId::new(99, 0))),
    ];
    for (index, result) in refusals.iter().enumerate() {
        assert!(result.is_err(), "case {index} should be refused");
        assert!(edit.changes().is_empty(), "case {index} left changes");
    }

    edit.set_page_annotation_redact_replacement(0, 0, Some(second_form_id))
        .expect("valid replacement");
    let document = reopened(edit);
    assert_eq!(
        document.redact_replacement_appearances(0).expect("reads"),
        vec![Some(second_form_id)]
    );
    let Object::Dictionary(dict) = document.get_object(ObjectId::new(4, 0)).expect("object") else {
        panic!("annotation dictionary");
    };
    assert_eq!(dict.get(b"RO"), Some(&Object::Reference(second_form_id)));

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_redact_replacement(0, 0, None)
        .expect("removes replacement");
    let document = reopened(edit);
    assert_eq!(
        document.redact_replacement_appearances(0).expect("reads"),
        vec![None]
    );
}
