use pdf2::{
    AnnotationReply, ChoiceOption, Document, FieldValue, MutableDocument, ObjectId, ReplyKind,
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

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn annotations_base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 0 20 10] >>",
        "<< /Type /Annot /Subtype /Text /Rect [20 0 30 10] >>",
    ])
}

#[test]
fn annotation_replies_thread_and_refuse_cycles() {
    let base = annotations_base();
    let doc = Document::open(base.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_replies(0).expect("reads"),
        vec![None, None, None]
    );

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_reply(0, 1, 0, ReplyKind::Group)
        .expect("writes");
    edit.set_page_annotation_reply(0, 2, 1, ReplyKind::Reply)
        .expect("writes");
    let doc = reopened(edit);
    let replies = doc.page_annotation_replies(0).expect("reads");
    assert_eq!(replies[0], None);
    assert_eq!(
        replies[1],
        Some(AnnotationReply {
            target: ObjectId::new(4, 0),
            target_index: Some(0),
            kind: ReplyKind::Group,
        })
    );
    assert_eq!(
        replies[2],
        Some(AnnotationReply {
            target: ObjectId::new(5, 0),
            target_index: Some(1),
            kind: ReplyKind::Reply,
        })
    );

    // A cycle and a self reply are refused without changing the annotation.
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_reply(0, 1, 0, ReplyKind::Reply)
        .expect("writes");
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_reply(0, 0, 1, ReplyKind::Reply)
            .is_err()
    );
    assert!(
        edit.set_page_annotation_reply(0, 1, 1, ReplyKind::Reply)
            .is_err()
    );
    assert!(
        edit.set_page_annotation_reply(0, 1, 7, ReplyKind::Reply)
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
    let doc = Document::open(before).expect("opens");
    let replies = doc.page_annotation_replies(0).expect("reads");
    assert_eq!(replies[0], None);
    assert!(replies[1].is_some());
    let mut edit = MutableDocument::new(doc);
    edit.clear_page_annotation_reply(0, 1).expect("clears");
    let doc = reopened(edit);
    assert_eq!(doc.page_annotation_replies(0).expect("reads")[1], None);

    // A direct target has no object to reference.
    let direct = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [<< /Subtype /Text /Rect [0 0 10 10] >> 4 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 0 20 10] >>",
    ]))
    .expect("opens");
    let mut edit = MutableDocument::new(direct);
    assert!(
        edit.set_page_annotation_reply(0, 1, 0, ReplyKind::Reply)
            .is_err()
    );
}

#[test]
fn annotation_replies_refuse_malformed_reads() {
    let bad_irt = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /IRT (not-a-reference) >>",
    ]))
    .expect("opens");
    assert!(bad_irt.page_annotation_replies(0).is_err());
    let bad_rt = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 0 20 10] /IRT 4 0 R /RT /Z >>",
    ]))
    .expect("opens");
    assert!(bad_rt.page_annotation_replies(0).is_err());
}

fn choice_base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R 7 0 R] >>",
        "<< /Annot /Subtype /Widget /T (Name) /FT /Tx /Rect [0 40 100 60] >>",
        "<< /Fields [6 0 R 7 0 R] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /T (Country) /FT /Ch /Rect [0 0 100 20] /Opt [(Alpha) (Beta)] >>",
        "<< /Type /Annot /Subtype /Widget /T (Combo) /FT /Ch /Ff 262144 /Rect [0 80 100 100] /Opt [(Alpha)] /V (Custom) >>",
    ])
}

#[test]
fn choice_field_options_author_and_refresh_selection() {
    let base = choice_base();
    let options = vec![
        ChoiceOption {
            export: "DE".into(),
            display: "Germany".into(),
        },
        ChoiceOption {
            export: "FR".into(),
            display: "France".into(),
        },
        ChoiceOption {
            export: "US".into(),
            display: "United States".into(),
        },
    ];
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_field_options("Country", &options).expect("writes");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Country")
        .expect("reads")
        .expect("present");
    assert_eq!(field.choices(&doc).expect("choices"), options);

    // A selection matches an option by display or export and /I follows a
    // reorder of the option list.
    let mut edit = MutableDocument::new(doc);
    edit.set_choice_with_need_appearances("Country", &["Germany"], Some(true))
        .expect("selects");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Country")
        .expect("reads")
        .expect("present");
    assert_eq!(field.value, Some(FieldValue::Text("DE".into())));
    let mut edit = MutableDocument::new(doc);
    let reordered = vec![
        ChoiceOption {
            export: "FR".into(),
            display: "France".into(),
        },
        ChoiceOption {
            export: "DE".into(),
            display: "Germany".into(),
        },
    ];
    edit.set_field_options("Country", &reordered)
        .expect("reorders");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Country")
        .expect("reads")
        .expect("present");
    assert_eq!(field.choices(&doc).expect("choices"), reordered);
    assert_eq!(field.value, Some(FieldValue::Text("DE".into())));
    assert_eq!(field.selected_indices(&doc).expect("indices"), vec![1]);

    // Removing the selected option from a non-editable field is refused; an
    // editable combo keeps a literal value that matches no option.
    let mut edit = MutableDocument::new(doc);
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_field_options(
            "Country",
            &[ChoiceOption {
                export: "FR".into(),
                display: "France".into(),
            }],
        )
        .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
    let combo = vec![
        ChoiceOption {
            export: "Alpha".into(),
            display: "Alpha".into(),
        },
        ChoiceOption {
            export: "Beta".into(),
            display: "Beta".into(),
        },
    ];
    edit.set_field_options("Combo", &combo)
        .expect("editable combo accepts options");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Combo").expect("reads").expect("present");
    assert_eq!(field.value, Some(FieldValue::Text("Custom".into())));
    assert_eq!(field.choices(&doc).expect("choices"), combo);
    assert!(field.selected_indices(&doc).expect("indices").is_empty());

    // Invalid option lists and non-choice fields are refused before writing.
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_field_options(
            "Name",
            &[ChoiceOption {
                export: "A".into(),
                display: "A".into(),
            }],
        )
        .is_err()
    );
    assert!(
        edit.set_field_options(
            "Country",
            &[
                ChoiceOption {
                    export: "A".into(),
                    display: "A".into(),
                },
                ChoiceOption {
                    export: "A".into(),
                    display: "B".into(),
                },
            ],
        )
        .is_err()
    );
    assert!(
        edit.set_field_options(
            "Country",
            &[ChoiceOption {
                export: String::new(),
                display: "A".into(),
            }],
        )
        .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);

    // Clearing removes /Opt and /I while keeping the field's value.
    let mut edit = MutableDocument::new(doc);
    edit.clear_field_options("Country").expect("clears");
    let doc = reopened(edit);
    let field = pdf2::field(&doc, "Country")
        .expect("reads")
        .expect("present");
    assert!(field.choices(&doc).expect("choices").is_empty());
    assert_eq!(field.value, Some(FieldValue::Text("DE".into())));
    assert!(field.selected_indices(&doc).expect("indices").is_empty());
}
