use pdf2::{Document, MetadataExtras, MetadataFields, MutableDocument, Object, PdfDate, Rect};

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

fn target_pdf() -> Vec<u8> {
    let content = stream("0 1 0 rg 0 0 100 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &content,
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn squiggly_caret_and_redact_annotations_round_trip() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.add_squiggly_annotation(
        0,
        Rect::new(10.0, 10.0, 60.0, 20.0),
        [1.0, 0.0, 0.0],
        Some("wave"),
    )
    .expect("squiggly");
    edit.add_caret_annotation(
        0,
        Rect::new(20.0, 30.0, 40.0, 50.0),
        [0.0, 0.0, 1.0],
        Some("caret here"),
    )
    .expect("caret");
    edit.add_redact_annotation(
        0,
        Rect::new(10.0, 60.0, 80.0, 80.0),
        [0.0, 0.0, 0.0],
        Some("REDACTED"),
    )
    .expect("redact");
    let document = reopened(edit);
    let page = document.page(0).expect("page");
    let annotations = document.annotations_on(&page).expect("annotations");
    assert_eq!(annotations.len(), 3);
    assert_eq!(annotations[0].subtype, "Squiggly");
    assert_eq!(annotations[1].subtype, "Caret");
    assert_eq!(annotations[2].subtype, "Redact");
    assert_eq!(annotations[2].contents, None);
    let id = annotations[2].id.expect("indirect");
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("redact dictionary");
    };
    let Object::String(text) = dict.get(b"OverlayText").expect("overlay") else {
        panic!("overlay string");
    };
    assert_eq!(text.text_value(), "REDACTED");
    assert!(dict.get(b"IC").is_some());
    assert!(dict.get(b"DA").is_some());
    assert!(dict.get(b"AP").is_some());
    let squiggly_id = annotations[0].id.expect("indirect");
    let Object::Dictionary(squiggly) = document.get_object(squiggly_id).expect("object") else {
        panic!("squiggly dictionary");
    };
    assert!(squiggly.get(b"QuadPoints").is_some());
}

#[test]
fn squiggly_caret_and_redact_refuse_bad_input_atomically() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    assert!(
        edit.add_squiggly_annotation(0, Rect::new(10.0, 10.0, 10.0, 20.0), [1.0, 0.0, 0.0], None)
            .is_err()
    );
    assert!(
        edit.add_caret_annotation(0, Rect::new(0.0, 0.0, 10.0, 10.0), [2.0, 0.0, 0.0], None)
            .is_err()
    );
    assert!(
        edit.add_redact_annotation(0, Rect::new(0.0, 0.0, 10.0, 10.0), [0.0; 3], Some(""))
            .is_err()
    );
    assert!(edit.changes().is_empty(), "refusals left no changes");
}

fn form_pdf() -> Vec<u8> {
    let empty = stream("");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
        "<< /Fields [5 0 R 6 0 R 7 0 R 11 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /FT /Tx /T (Name) /V (Changed) /DV (Default) >>",
        "<< /FT /Ch /T (Choice) /Opt [(Alpha) (Beta)] /V (Beta) /DV (Alpha) >>",
        "<< /FT /Btn /T (Check) /V /Yes /DV /Yes /Kids [8 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /Parent 7 0 R /Rect [0 0 10 10] /AP << /N << /Off 9 0 R /Yes 10 0 R >> >> >>",
        &empty,
        &empty,
        "<< /FT /Btn /T (Box) /V /On /Kids [12 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /Parent 11 0 R /Rect [0 0 10 10] /AP << /N << /Off 9 0 R /On 10 0 R >> >> >>",
    ])
}

fn field_value(document: &Document, name: &str) -> Option<String> {
    pdf2::field(document, name)
        .expect("field")
        .and_then(|field| field.value.map(|value| value.as_text().to_owned()))
}

#[test]
fn reset_form_field_and_reset_form_restore_defaults() {
    let mut edit = MutableDocument::new(Document::open(form_pdf()).expect("opens"));
    edit.reset_form_field("Name").expect("resets name");
    let document = reopened(edit);
    assert_eq!(field_value(&document, "Name").as_deref(), Some("Default"));
    assert_eq!(field_value(&document, "Choice").as_deref(), Some("Beta"));

    let mut edit = MutableDocument::new(Document::open(form_pdf()).expect("opens"));
    edit.reset_form().expect("resets form");
    let document = reopened(edit);
    assert_eq!(field_value(&document, "Name").as_deref(), Some("Default"));
    assert_eq!(field_value(&document, "Choice").as_deref(), Some("Alpha"));
    let check_id = pdf2::field(&document, "Check")
        .expect("field")
        .expect("check")
        .widgets[0]
        .id
        .expect("widget id");
    let Object::Dictionary(check) = document.get_object(check_id).expect("widget") else {
        panic!("widget dictionary");
    };
    assert_eq!(
        check.get(b"AS").and_then(Object::as_name),
        Some(b"Yes".as_slice())
    );
    let box_id = pdf2::field(&document, "Box")
        .expect("field")
        .expect("box")
        .widgets[0]
        .id
        .expect("widget id");
    let Object::Dictionary(box_widget) = document.get_object(box_id).expect("widget") else {
        panic!("widget dictionary");
    };
    assert_eq!(
        box_widget.get(b"AS").and_then(Object::as_name),
        Some(b"Off".as_slice())
    );
    assert_eq!(field_value(&document, "Box"), None);
}

#[test]
fn reset_form_field_refuses_unknown_and_leaves_overlay_clean() {
    let mut edit = MutableDocument::new(Document::open(form_pdf()).expect("opens"));
    assert!(edit.reset_form_field("Missing").is_err());
    assert!(edit.changes().is_empty(), "refusal left no changes");
    edit.reset_form_field("Check").expect("resets button");
    assert!(!edit.changes().is_empty());
}

#[test]
fn document_piece_info_round_trips_and_clears() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    let date = PdfDate::parse("D:20261224120000Z").expect("date");
    edit.set_document_piece("Acme", Some(&date), Some(Object::Integer(7)))
        .expect("sets piece");
    let document = reopened(edit);
    let pieces = document.document_piece_info().expect("reads pieces");
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].application, "Acme");
    assert_eq!(
        pieces[0].last_modified.as_ref().map(PdfDate::format),
        Some("D:20261224120000Z".to_owned())
    );
    assert_eq!(pieces[0].private_type.as_deref(), Some("integer"));

    let mut edit = MutableDocument::new(document);
    edit.set_document_piece("Beta", None, None).expect("second");
    let document = reopened(edit);
    let pieces = document.document_piece_info().expect("reads pieces");
    assert_eq!(pieces.len(), 2);
    let mut edit = MutableDocument::new(document);
    edit.clear_document_piece("Acme").expect("clears one");
    let document = reopened(edit);
    let pieces = document.document_piece_info().expect("reads pieces");
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].application, "Beta");
    let mut edit = MutableDocument::new(document);
    edit.clear_document_piece_info().expect("clears all");
    let document = reopened(edit);
    assert!(document.document_piece_info().expect("reads").is_empty());
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    assert!(
        edit.set_document_piece("", None, None).is_err(),
        "empty application refused"
    );
    assert!(edit.changes().is_empty());
}

#[test]
fn rename_attachment_updates_name_tree_filespec_and_associated_file() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.attach_file_to_document("old.txt", b"payload", Some("desc"), Some("Data"))
        .expect("attaches");
    edit.rename_attachment("old.txt", "new.txt")
        .expect("renames");
    let document = reopened(edit);
    let embedded = document.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1);
    assert_eq!(embedded[0].name, "new.txt");
    assert_eq!(embedded[0].filename.as_deref(), Some("new.txt"));
    assert_eq!(embedded[0].description.as_deref(), Some("desc"));
    assert_eq!(
        document.embedded_file_data(&embedded[0]).expect("data"),
        b"payload"
    );
    let associated = document.associated_files().expect("associated");
    assert_eq!(associated.len(), 1);
    assert_eq!(associated[0].1.filename.as_deref(), Some("new.txt"));
    assert_eq!(associated[0].1.relationship.as_deref(), Some("Data"));
}

#[test]
fn rename_attachment_refuses_unknown_duplicate_and_bad_names_atomically() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.attach_file("a.txt", b"a", None).expect("attaches a");
    edit.attach_file("b.txt", b"b", None).expect("attaches b");
    let before = edit.save_incremental().expect("before");
    assert!(edit.rename_attachment("missing.txt", "c.txt").is_err());
    assert!(edit.rename_attachment("a.txt", "b.txt").is_err());
    assert!(edit.rename_attachment("a.txt", "../bad").is_err());
    assert_eq!(edit.save_incremental().expect("after"), before);
    edit.rename_attachment("a.txt", "c.txt").expect("renames");
    let document = reopened(edit);
    let names: Vec<String> = document
        .embedded_files()
        .expect("embedded")
        .into_iter()
        .map(|file| file.name)
        .collect();
    assert_eq!(names, vec!["b.txt", "c.txt"]);
}

#[test]
fn xmp_keywords_and_language_round_trip_and_refuse_empty() {
    let fields = MetadataFields {
        title: Some("Title".into()),
        ..Default::default()
    };
    let extras = MetadataExtras {
        keywords: vec!["alpha & beta".into(), "second".into()],
        language: Some("en-GB".into()),
    };
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.set_metadata_with_extras(&fields, &extras)
        .expect("writes");
    let document = reopened(edit);
    let read = document
        .metadata_fields()
        .expect("reads")
        .expect("packet present");
    assert_eq!(read.title.as_deref(), Some("Title"));
    let read_extras = document
        .metadata_extras()
        .expect("reads")
        .expect("packet present");
    assert_eq!(read_extras.keywords, vec!["alpha & beta", "second"]);
    assert_eq!(read_extras.language.as_deref(), Some("en-GB"));
    let raw = String::from_utf8(document.metadata().expect("raw").expect("xmp")).expect("utf8");
    assert!(raw.contains("<dc:subject><rdf:Bag>"), "{raw}");
    assert!(raw.contains("<dc:language><rdf:Bag>"), "{raw}");

    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    let empty = MetadataExtras {
        keywords: vec![String::new()],
        ..Default::default()
    };
    assert!(edit.set_metadata_extras(&empty).is_err());
    assert!(edit.changes().is_empty());
}
