use pdf2::{
    Action, Collection, CollectionField, CollectionSort, Document, DocumentBuilder,
    MutableDocument, PageGroup, Rect,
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

fn form_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 80 30] >>",
    ])
}

#[test]
fn form_field_metadata_authoring_round_trips_and_clears() {
    let mut edit = MutableDocument::new(Document::open(form_pdf()).expect("opens"));
    edit.set_field_tooltip("Name", Some("Your name"))
        .expect("tip");
    edit.set_field_mapping_name("Name", Some("name_map"))
        .expect("map");
    edit.set_field_rich_text("Name", Some("rich value"))
        .expect("rich");
    edit.set_field_default_style("Name", Some("Helvetica 12"))
        .expect("style");
    let saved = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    let metadata = &saved.form_field_metadata().expect("metadata")[0];
    assert_eq!(metadata.tooltip.as_deref(), Some("Your name"));
    assert_eq!(metadata.mapping_name.as_deref(), Some("name_map"));
    assert_eq!(metadata.rich_text_value.as_deref(), Some("rich value"));
    assert_eq!(metadata.default_style.as_deref(), Some("Helvetica 12"));

    let mut edit = MutableDocument::new(saved);
    edit.set_field_tooltip("Name", None).expect("clears tip");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    let metadata = &cleared.form_field_metadata().expect("metadata")[0];
    assert_eq!(metadata.tooltip, None);
    assert_eq!(metadata.mapping_name.as_deref(), Some("name_map"));

    let mut edit = MutableDocument::new(cleared);
    assert!(edit.set_field_tooltip("Missing", Some("x")).is_err());
    let long = "x".repeat(4097);
    assert!(
        edit.set_field_default_style("Name", Some(long.as_str()))
            .is_err()
    );
    assert!(edit.changes().is_empty());
}

#[test]
fn page_transition_effect_round_trips_and_refuses_invalid() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder
        .set_page_transition(0, Some("Split"), Some(1.5))
        .expect("style");
    builder
        .set_page_transition_effect(0, Some("V"), Some("O"), Some(90))
        .expect("effect");
    let bytes = builder.save().expect("saves");
    let doc = Document::open(bytes).expect("opens");
    let transition = doc.page_transition(0).expect("reads").expect("present");
    assert_eq!(transition.style.as_deref(), Some("Split"));
    assert_eq!(transition.duration, Some(1.5));
    assert_eq!(transition.dimension.as_deref(), Some("V"));
    assert_eq!(transition.motion.as_deref(), Some("O"));
    assert_eq!(transition.direction.as_deref(), Some("90"));

    let mut edit = MutableDocument::new(doc);
    edit.set_page_transition_effect(0, Some("H"), None, Some(270))
        .expect("updates");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    let transition = updated.page_transition(0).expect("reads").expect("present");
    assert_eq!(transition.style.as_deref(), Some("Split"));
    assert_eq!(transition.dimension.as_deref(), Some("H"));
    assert_eq!(transition.motion, None);
    assert_eq!(transition.direction.as_deref(), Some("270"));

    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_page_transition_effect(0, Some("V"), None, None)
        .expect_err("no /Trans on the page");
    builder
        .set_page_transition(0, Some("Box"), None)
        .expect("style");
    let before = builder.save().expect("saves");
    assert!(
        builder
            .set_page_transition_effect(0, Some("X"), None, None)
            .is_err()
    );
    assert!(
        builder
            .set_page_transition_effect(0, None, Some("Q"), None)
            .is_err()
    );
    assert!(
        builder
            .set_page_transition_effect(0, None, None, Some(45))
            .is_err()
    );
    assert_eq!(builder.save().expect("saves"), before);

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Trans (bad) >>",
    ]))
    .expect("opens");
    let mut edit = MutableDocument::new(malformed);
    assert!(
        edit.set_page_transition_effect(0, Some("H"), None, None)
            .is_err()
    );
}

#[test]
fn page_group_round_trips_reads_and_reports_transparency() {
    let group = PageGroup {
        color_space: Some("DeviceRGB".into()),
        isolated: true,
        knockout: false,
    };
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder.set_page_group(0, &group).expect("sets group");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(doc.page_group(0).expect("reads"), Some(group.clone()));
    assert!(doc.page_uses_transparency(0).expect("transparency"));

    let mut edit = MutableDocument::new(doc);
    edit.set_page_group(
        0,
        &PageGroup {
            color_space: None,
            isolated: false,
            knockout: true,
        },
    )
    .expect("updates");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        updated.page_group(0).expect("reads"),
        Some(PageGroup {
            color_space: None,
            isolated: false,
            knockout: true,
        })
    );
    let mut edit = MutableDocument::new(updated);
    edit.clear_page_group(0).expect("clears");
    assert_eq!(
        Document::open(edit.save_incremental().expect("saves"))
            .expect("opens")
            .page_group(0)
            .expect("reads"),
        None
    );

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group << /S /Other >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group << /S /Transparency /CS [/DeviceRGB] >> >>",
    ]))
    .expect("opens");
    assert!(malformed.page_group(0).is_err());
    assert!(malformed.page_group(1).is_err());
}

#[test]
fn encrypted_builder_round_trips_group_and_transition_effect() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_page_transition(0, Some("Wipe"), Some(2.0))
        .expect("style");
    builder
        .set_page_transition_effect(0, Some("V"), Some("O"), Some(180))
        .expect("effect");
    builder
        .set_page_group(
            0,
            &PageGroup {
                color_space: Some("DeviceGray".into()),
                isolated: true,
                knockout: true,
            },
        )
        .expect("group");
    builder.encrypt(b"user", b"owner", -4);
    let doc = Document::open_with_password(builder.save().expect("saves"), b"user").expect("opens");
    let transition = doc.page_transition(0).expect("reads").expect("present");
    assert_eq!(transition.style.as_deref(), Some("Wipe"));
    assert_eq!(transition.dimension.as_deref(), Some("V"));
    assert_eq!(transition.motion.as_deref(), Some("O"));
    assert_eq!(transition.direction.as_deref(), Some("180"));
    assert_eq!(
        doc.page_group(0).expect("reads"),
        Some(PageGroup {
            color_space: Some("DeviceGray".into()),
            isolated: true,
            knockout: true,
        })
    );
}

#[test]
fn additional_actions_read_catalog_and_page_triggers() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AA << /WC << /S /URI /URI (https://example.org/close) >> /WP << /S /GoTo /D [3 0 R /Fit] >> /DP << /S /Named /N /NextPage >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AA << /O << /S /Named /N /NextPage >> /C << /S /Hide /T [(F)] /H false >> >> >>",
    ]))
    .expect("opens");
    let catalog = doc
        .catalog_additional_actions()
        .expect("reads")
        .expect("present");
    assert!(
        matches!(&catalog.will_close, Some(Action::Uri(uri)) if uri == "https://example.org/close")
    );
    assert!(
        matches!(&catalog.will_print, Some(Action::GoTo(destination)) if destination.page == Some(0))
    );
    assert!(matches!(&catalog.did_print, Some(Action::Named(name)) if name == "NextPage"));
    assert_eq!(catalog.will_save, None);
    let page = doc
        .page_additional_actions(0)
        .expect("reads")
        .expect("present");
    assert!(matches!(&page.open, Some(Action::Named(name)) if name == "NextPage"));
    assert!(
        matches!(&page.close, Some(Action::Hide { fields, hidden: false }) if fields.len() == 1 && fields[0] == "F")
    );

    let absent = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]))
    .expect("opens");
    assert_eq!(absent.catalog_additional_actions().expect("reads"), None);
    assert_eq!(absent.page_additional_actions(0).expect("reads"), None);

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AA << /WC (not-an-action) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AA 42 >>",
    ]))
    .expect("opens");
    assert!(malformed.catalog_additional_actions().is_err());
    assert!(malformed.page_additional_actions(0).is_err());
}

#[test]
fn collection_reads_view_sort_and_schema_fields() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Type /Collection /View /T /Sort << /S /name /A false >> /Schema << /name << /Subtype /S /Order 0 >> /when << /Subtype /D /Order 1 /ReadOnly true /Editable true >> >> >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    let collection = doc.collection().expect("reads").expect("present");
    assert_eq!(
        collection,
        Collection {
            view: Some("T".into()),
            sort: Some(CollectionSort {
                key: "name".into(),
                ascending: false,
            }),
            fields: vec![
                CollectionField {
                    name: "name".into(),
                    subtype: "S".into(),
                    order: Some(0),
                    read_only: false,
                    hidden: false,
                    editable: false,
                },
                CollectionField {
                    name: "when".into(),
                    subtype: "D".into(),
                    order: Some(1),
                    read_only: true,
                    hidden: false,
                    editable: true,
                },
            ],
        }
    );
    let absent = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert_eq!(absent.collection().expect("reads"), None);

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Schema << /name << /Subtype /X >> >> >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert!(malformed.collection().is_err());
}
