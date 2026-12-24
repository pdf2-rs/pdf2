use pdf2::{
    DestinationView, Document, MutableDocument, NamedDestinationEntry, Object, OutlineDestination,
    Rect,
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

fn target_pdf() -> Vec<u8> {
    let content = stream("0 1 0 rg 0 0 100 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &content,
    ])
}

fn two_pages() -> Vec<u8> {
    let first = stream("0 1 0 rg 0 0 100 100 re f\n");
    let second = stream("1 0 0 rg 0 0 100 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &first,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 6 0 R >>",
        &second,
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn file_attachment_annotation_round_trips_and_reads_data() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.add_file_attachment_annotation(
        0,
        Rect::new(10.0, 10.0, 40.0, 40.0),
        "report.txt",
        b"attached bytes",
        Some("Quarterly report"),
        [0.0, 0.0, 1.0],
    )
    .expect("adds attachment annotation");
    let document = reopened(edit);
    let annotations = document
        .annotations_on(&document.page(0).expect("page"))
        .expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].subtype, "FileAttachment");
    assert_eq!(annotations[0].contents.as_deref(), Some("Quarterly report"));
    let files = document
        .file_attachment_annotations(0)
        .expect("file attachments");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].annotation_index, 0);
    assert_eq!(files[0].icon.as_deref(), Some("Paperclip"));
    assert_eq!(files[0].filename.as_deref(), Some("report.txt"));
    assert_eq!(files[0].data, b"attached bytes");
    assert_eq!(files[0].rect, Rect::new(10.0, 10.0, 40.0, 40.0));
    let embedded = document.embedded_files().expect("embedded files");
    assert!(
        embedded.iter().any(|file| file.name == "report.txt"
            && file.description.as_deref() == Some("Quarterly report"))
    );
}

#[test]
fn file_attachment_annotation_refuses_bad_input_without_mutating() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    assert!(
        edit.add_file_attachment_annotation(
            0,
            Rect::new(10.0, 10.0, 10.0, 40.0),
            "a.txt",
            b"x",
            None,
            [0.0; 3],
        )
        .is_err()
    );
    assert!(
        edit.add_file_attachment_annotation(
            0,
            Rect::new(10.0, 10.0, 40.0, 40.0),
            "a.txt",
            b"x",
            None,
            [2.0, 0.0, 0.0],
        )
        .is_err()
    );
    edit.add_file_attachment_annotation(
        0,
        Rect::new(10.0, 10.0, 40.0, 40.0),
        "once.txt",
        b"first",
        None,
        [0.0; 3],
    )
    .expect("first");
    assert!(
        edit.add_file_attachment_annotation(
            0,
            Rect::new(10.0, 10.0, 40.0, 40.0),
            "once.txt",
            b"second",
            None,
            [0.0; 3],
        )
        .is_err()
    );
    let document = reopened(edit);
    let files = document.file_attachment_annotations(0).expect("read");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].data, b"first");
    assert!(document.file_attachment_annotations(9).is_err());
}

#[test]
fn stamp_annotation_round_trips_and_refuses_bad_names() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.add_stamp_annotation(
        0,
        Rect::new(10.0, 20.0, 90.0, 50.0),
        "Approved",
        Some("Signed off"),
        [0.8, 0.0, 0.0],
    )
    .expect("stamp");
    let document = reopened(edit);
    let annotations = document
        .annotations_on(&document.page(0).expect("page"))
        .expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].subtype, "Stamp");
    assert_eq!(annotations[0].contents.as_deref(), Some("Signed off"));
    let id = annotations[0].id.expect("indirect annotation");
    let Object::Dictionary(dict) = document.get_object(id).expect("object") else {
        panic!("annotation dictionary");
    };
    assert_eq!(
        dict.get(b"Name").and_then(Object::as_name),
        Some(b"Approved".as_slice())
    );
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    assert!(
        edit.add_stamp_annotation(0, Rect::new(0.0, 0.0, 50.0, 20.0), "", None, [0.0; 3])
            .is_err()
    );
    assert!(
        edit.add_stamp_annotation(
            0,
            Rect::new(0.0, 0.0, 50.0, 20.0),
            "bad\nname",
            None,
            [0.0; 3]
        )
        .is_err()
    );
    assert!(
        edit.add_stamp_annotation(
            0,
            Rect::new(0.0, 0.0, 50.0, 20.0),
            &"x".repeat(80),
            None,
            [0.0; 3]
        )
        .is_err()
    );
    let document = reopened(edit);
    assert!(
        document
            .annotations_on(&document.page(0).expect("page"))
            .expect("annotations")
            .is_empty()
    );
}

fn forms_pdf() -> Document {
    Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("forms fixture opens")
}

fn field_names(document: &Document) -> Vec<String> {
    pdf2::fields(document)
        .expect("fields")
        .into_iter()
        .map(|field| field.name)
        .collect()
}

#[test]
fn rename_form_field_changes_terminal_segment_and_children() {
    let document = forms_pdf();
    assert!(field_names(&document).iter().any(|name| name == "Agree"));
    let mut edit = MutableDocument::new(
        Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens"),
    );
    let new_name = edit.rename_form_field("Agree", "Accept").expect("renames");
    assert_eq!(new_name, "Accept");
    let document = reopened(edit);
    let names = field_names(&document);
    assert!(names.iter().any(|name| name == "Accept"), "{names:?}");
    assert!(!names.iter().any(|name| name == "Agree"), "{names:?}");

    let mut edit = MutableDocument::new(
        Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens"),
    );
    let new_name = edit
        .rename_form_field("Name.First", "Middle")
        .expect("renames child");
    assert_eq!(new_name, "Name.Middle");
    let document = reopened(edit);
    let names = field_names(&document);
    assert!(names.iter().any(|name| name == "Name.Middle"), "{names:?}");
    assert!(!names.iter().any(|name| name == "Name.First"), "{names:?}");

    let mut edit = MutableDocument::new(
        Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens"),
    );
    let new_name = edit
        .rename_form_field("Name", "Person")
        .expect("renames parent");
    assert_eq!(new_name, "Person");
    let document = reopened(edit);
    let names = field_names(&document);
    assert!(names.iter().any(|name| name == "Person.First"), "{names:?}");
}

#[test]
fn rename_form_field_refuses_collisions_and_bad_names_atomically() {
    let mut edit = MutableDocument::new(
        Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens"),
    );
    assert!(edit.rename_form_field("Agree", "Name.First").is_err());
    assert!(edit.rename_form_field("Agree", "Name").is_err());
    assert!(edit.rename_form_field("Agree", "").is_err());
    assert!(edit.rename_form_field("Agree", "A.B").is_err());
    assert!(edit.rename_form_field("Missing", "Other").is_err());
    let document = reopened(edit);
    let names = field_names(&document);
    assert!(names.iter().any(|name| name == "Agree"), "{names:?}");
    assert!(names.iter().any(|name| name == "Name.First"), "{names:?}");
}

#[test]
fn rename_form_field_refuses_a_wide_anonymous_field_tree() {
    // A small shared `/Kids` tree expands to 131 071 anonymous node visits
    // (16 binary levels); the traversal cap must fire before it finishes.
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 22 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /T /Agree /FT /Btn >>".to_owned(),
    ];
    for level in 0..16 {
        let node = 5 + level;
        let child = node + 1;
        objects.push(format!("<< /Kids [{child} 0 R {child} 0 R] >>"));
    }
    objects.push("<< /FT /Tx >>".to_owned());
    objects.push("<< /Fields [5 0 R 4 0 R] >>".to_owned());
    let refs: Vec<&str> = objects.iter().map(String::as_str).collect();
    let bytes = pdf(&refs);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let error = edit
        .rename_form_field("Agree", "Accept")
        .expect_err("wide anonymous tree is refused");
    assert!(matches!(error, pdf2::Error::TooMany { .. }), "{error:?}");
    assert!(
        edit.changes().is_empty(),
        "the refused rename left no changes"
    );
}

#[test]
fn single_named_destinations_add_replace_and_remove() {
    let mut edit = MutableDocument::new(Document::open(two_pages()).expect("opens"));
    edit.set_named_destinations(&[
        NamedDestinationEntry {
            name: "Intro".to_owned(),
            destination: OutlineDestination {
                page: 0,
                view: DestinationView::Fit,
            },
        },
        NamedDestinationEntry {
            name: "End".to_owned(),
            destination: OutlineDestination {
                page: 1,
                view: DestinationView::Fit,
            },
        },
    ])
    .expect("sets two");
    edit.set_named_destination(&NamedDestinationEntry {
        name: "Middle".to_owned(),
        destination: OutlineDestination {
            page: 1,
            view: DestinationView::Xyz {
                left: Some(10.0),
                top: Some(20.0),
                zoom: Some(1.5),
            },
        },
    })
    .expect("adds one");
    edit.set_named_destination(&NamedDestinationEntry {
        name: "Intro".to_owned(),
        destination: OutlineDestination {
            page: 1,
            view: DestinationView::Fit,
        },
    })
    .expect("replaces one");
    let document = reopened(edit);
    let names: Vec<String> = document
        .named_destinations()
        .expect("reads")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, vec!["End", "Intro", "Middle"]);
    let intro = document
        .named_destinations()
        .expect("reads")
        .into_iter()
        .find(|entry| entry.name == "Intro")
        .expect("intro");
    assert_eq!(intro.destination.page, Some(1));
    assert_eq!(intro.destination.kind, pdf2::DestinationKind::Fit);

    let mut edit = MutableDocument::new(document);
    edit.remove_named_destination("End").expect("removes");
    let document = reopened(edit);
    let names: Vec<String> = document
        .named_destinations()
        .expect("reads")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, vec!["Intro", "Middle"]);
    let mut edit = MutableDocument::new(document);
    assert!(edit.remove_named_destination("Missing").is_err());
    assert!(
        edit.set_named_destination(&NamedDestinationEntry {
            name: "Bad".to_owned(),
            destination: OutlineDestination {
                page: 9,
                view: DestinationView::Fit,
            },
        })
        .is_err()
    );
    let names: Vec<String> = reopened(edit)
        .named_destinations()
        .expect("reads")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, vec!["Intro", "Middle"]);
}

#[test]
fn single_named_destination_migrates_a_legacy_dests_dictionary() {
    let legacy = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /Old [3 0 R /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]);
    let document = Document::open(legacy.clone()).expect("opens");
    assert_eq!(document.named_destinations().expect("reads").len(), 1);
    let mut edit = MutableDocument::new(Document::open(legacy.clone()).expect("opens"));
    edit.set_named_destination(&NamedDestinationEntry {
        name: "New".to_owned(),
        destination: OutlineDestination {
            page: 0,
            view: DestinationView::Fit,
        },
    })
    .expect("adds");
    let document = reopened(edit);
    let mut names: Vec<String> = document
        .named_destinations()
        .expect("reads")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    names.sort();
    assert_eq!(names, vec!["New", "Old"]);
    let mut edit = MutableDocument::new(document);
    edit.remove_named_destination("Old")
        .expect("removes legacy");
    let document = reopened(edit);
    let names: Vec<String> = document
        .named_destinations()
        .expect("reads")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, vec!["New"]);
}
