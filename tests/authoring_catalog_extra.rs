//! Round-trip and refusal tests for developer extensions, output intents,
//! catalog associated files and page presentation authoring across
//! `DocumentBuilder` and `MutableDocument`.

use pdf2::{
    DeveloperExtension, Document, DocumentBuilder, Error, MutableDocument, OutputIntentEntry, Rect,
};

fn builder_with_pages() -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 100.0), Vec::new());
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), Vec::new());
    builder
}

fn open_mutable() -> Document {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ];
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
    Document::open(out).expect("opens")
}

fn extension(developer: &str, base: Option<&str>, level: Option<i64>) -> DeveloperExtension {
    DeveloperExtension {
        developer: developer.to_owned(),
        base_version: base.map(str::to_owned),
        extension_level: level,
    }
}

fn intent() -> OutputIntentEntry {
    OutputIntentEntry {
        subtype: "GTS_PDFA1".to_owned(),
        output_condition_identifier: Some("FOGRA39".to_owned()),
        output_condition: Some("Coated FOGRA39".to_owned()),
        registry_name: Some("http://www.color.org".to_owned()),
        info: Some("Press profile".to_owned()),
        profile: Some(b"ICC-profile-bytes".to_vec()),
        profile_components: Some(4),
    }
}

/// One fresh object number remains: `/Size 4294967295` makes the first added
/// object take `u32::MAX` and exhausts the space for the next one.
fn pdf_with_one_object_number_left() -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]
    .iter()
    .enumerate()
    {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 4294967295 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

#[test]
fn output_intent_write_is_atomic_on_object_number_exhaustion() {
    let mut edit =
        MutableDocument::new(Document::open(pdf_with_one_object_number_left()).expect("opens"));
    let next_before = edit.next_object();
    assert_eq!(next_before, u32::MAX, "one fresh number remains");
    let before = edit.save_incremental().expect("before");

    let error = edit
        .set_output_intents(&[intent(), intent()])
        .expect_err("second embedded profile exhausts object numbers");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "object numbers",
            ..
        }
    ));
    assert_eq!(edit.next_object(), next_before, "no number was consumed");
    assert!(edit.changes().is_empty(), "no profile stream was kept");
    assert_eq!(
        edit.save_incremental().expect("unchanged after refusal"),
        before
    );

    let error = edit
        .set_output_intents_with_profile_refs(&[intent(), intent()], &[None, None])
        .expect_err("second embedded profile exhausts object numbers");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "object numbers",
            ..
        }
    ));
    assert_eq!(edit.next_object(), next_before, "no number was consumed");
    assert!(edit.changes().is_empty(), "no profile stream was kept");
    assert_eq!(
        edit.save_incremental().expect("unchanged after refusal"),
        before
    );

    // A single profile still fits in the one remaining number.
    edit.set_output_intents(&[intent()])
        .expect("one embedded profile fits");
    assert_eq!(edit.next_object(), u32::MAX);
}

#[test]
fn builder_extensions_round_trip_replace_clear_and_refuse() {
    let mut builder = builder_with_pages();
    builder
        .set_developer_extensions(&[
            extension("X", Some("2.0"), None),
            extension("ADBE", Some("1.7"), Some(3)),
        ])
        .expect("set extensions");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let entries = reopened.extensions().expect("extensions");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].developer, "ADBE");
    assert_eq!(entries[0].base_version.as_deref(), Some("1.7"));
    assert_eq!(entries[0].extension_level, Some(3));
    assert_eq!(entries[1].developer, "X");
    assert_eq!(entries[1].base_version.as_deref(), Some("2.0"));

    let before = builder.save().expect("before refusals");
    assert!(
        builder
            .set_developer_extensions(&[
                extension("ADBE", Some("1.7"), None),
                extension("ADBE", Some("1.7"), None),
            ])
            .is_err()
    );
    assert!(
        builder
            .set_developer_extensions(&[extension("", Some("1.7"), None)])
            .is_err()
    );
    assert!(
        builder
            .set_developer_extensions(&[extension("ADBE", None, None)])
            .is_err()
    );
    assert!(
        builder
            .set_developer_extensions(&[extension("ADBE", Some("1.7"), Some(-1))])
            .is_err()
    );
    assert!(
        builder
            .set_developer_extensions(&[extension("ADBE", Some(""), None)])
            .is_err()
    );
    let refused = builder
        .set_developer_extensions(&[
            extension("OK", Some("2.0"), None),
            extension("OK", None, Some(1)),
        ])
        .expect_err("duplicate refused");
    assert!(matches!(refused, Error::Malformed { .. }));
    assert_eq!(builder.save().expect("unchanged"), before);
    builder.clear_developer_extensions().expect("clear");
    let plain = Document::open(builder.save().expect("save after clear")).expect("reopen");
    assert!(plain.extensions().expect("extensions").is_empty());
}

#[test]
fn builder_output_intents_round_trip_clear_encrypt_and_refuse() {
    let mut builder = builder_with_pages();
    builder
        .set_output_intents(&[intent()])
        .expect("set output intents");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let intents = reopened.output_intents().expect("intents");
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0].subtype, "GTS_PDFA1");
    assert_eq!(
        intents[0].output_condition_identifier.as_deref(),
        Some("FOGRA39")
    );
    assert_eq!(
        reopened
            .output_intent_profile(&intents[0])
            .expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );

    let before = builder.save().expect("before refusals");
    let mut missing_components = intent();
    missing_components.profile_components = None;
    assert!(builder.set_output_intents(&[missing_components]).is_err());
    let mut bad_components = intent();
    bad_components.profile_components = Some(2);
    assert!(builder.set_output_intents(&[bad_components]).is_err());
    let mut empty_profile = intent();
    empty_profile.profile = Some(Vec::new());
    assert!(builder.set_output_intents(&[empty_profile]).is_err());
    let mut empty_subtype = intent();
    empty_subtype.subtype = String::new();
    assert!(builder.set_output_intents(&[empty_subtype]).is_err());
    let mut huge_profile = intent();
    huge_profile.profile = Some(vec![0; (16 << 20) + 1]);
    assert!(matches!(
        builder.set_output_intents(&[huge_profile]),
        Err(Error::TooMany {
            what: "an output intent profile",
            limit,
        }) if limit == 16 << 20
    ));
    assert_eq!(builder.save().expect("unchanged"), before);

    let mut encrypted = builder_with_pages();
    encrypted.set_output_intents(&[intent()]).expect("intents");
    encrypted.encrypt(b"user", b"owner", -4);
    let bytes = encrypted.save().expect("encrypted save");
    let reopened = Document::open_with_password(bytes, b"user").expect("decrypt");
    let intents = reopened.output_intents().expect("intents");
    assert_eq!(
        reopened
            .output_intent_profile(&intents[0])
            .expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );

    builder.clear_output_intents().expect("clear");
    let plain = Document::open(builder.save().expect("save after clear")).expect("reopen");
    assert!(plain.output_intents().expect("intents").is_empty());
}

#[test]
fn builder_catalog_associated_files_round_trip_and_refuse() {
    let mut builder = builder_with_pages();
    builder
        .attach_file_to_document(
            "policy.xml",
            b"<policy/>",
            Some("Document policy"),
            Some("Data"),
        )
        .expect("attach to document");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let associated = reopened.associated_files().expect("associated");
    assert_eq!(associated.len(), 1);
    assert_eq!(associated[0].0, None);
    assert_eq!(associated[0].1.filename.as_deref(), Some("policy.xml"));
    assert_eq!(
        associated[0].1.description.as_deref(),
        Some("Document policy")
    );
    assert_eq!(associated[0].1.relationship.as_deref(), Some("Data"));
    assert_eq!(
        reopened
            .associated_file_data(&associated[0].1)
            .expect("data"),
        b"<policy/>"
    );
    let embedded = reopened.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1);

    let before = builder.save().expect("before refusals");
    assert!(
        builder
            .attach_file_to_document("policy.xml", b"x", None, None)
            .is_err()
    );
    assert!(
        builder
            .attach_file_to_document("bad/name", b"x", None, None)
            .is_err()
    );
    assert!(
        builder
            .attach_file_to_document("rel.bin", b"x", None, Some(""))
            .is_err()
    );
    assert_eq!(builder.save().expect("unchanged"), before);
}

#[test]
fn builder_page_presentation_round_trip_clear_and_refuse() {
    let mut builder = builder_with_pages();
    builder
        .set_page_transition(1, Some("Split"), Some(1.5))
        .expect("transition");
    builder.set_page_duration(0, Some(7.25)).expect("duration");
    builder.set_page_tab_order(1, Some("S")).expect("tab order");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let transition = reopened
        .page_transition(1)
        .expect("transition read")
        .expect("present");
    assert_eq!(transition.style.as_deref(), Some("Split"));
    assert_eq!(transition.duration, Some(1.5));
    assert_eq!(reopened.page_duration(0).expect("duration"), Some(7.25));
    assert_eq!(
        reopened.page_tab_order(1).expect("order").as_deref(),
        Some("S")
    );

    let before = builder.save().expect("before refusals");
    assert!(builder.set_page_transition(0, Some("Bogus"), None).is_err());
    assert!(
        builder
            .set_page_transition(0, Some("Wipe"), Some(-1.0))
            .is_err()
    );
    assert!(builder.set_page_transition(0, None, Some(1.0)).is_err());
    assert!(builder.set_page_duration(0, Some(-0.5)).is_err());
    assert!(builder.set_page_duration(0, Some(f64::NAN)).is_err());
    assert!(builder.set_page_tab_order(0, Some("X")).is_err());
    assert!(builder.set_page_tab_order(5, Some("R")).is_err());
    assert!(builder.set_page_transition(5, Some("Fade"), None).is_err());
    assert_eq!(builder.save().expect("unchanged"), before);

    builder.clear_page_transition(1).expect("clear trans");
    builder.clear_page_duration(0).expect("clear dur");
    builder.clear_page_tab_order(1).expect("clear tabs");
    let plain = Document::open(builder.save().expect("save after clear")).expect("reopen");
    assert!(plain.page_transition(1).expect("transition").is_none());
    assert!(plain.page_duration(0).expect("duration").is_none());
    assert!(plain.page_tab_order(1).expect("order").is_none());
}

#[test]
fn mutable_document_catalog_and_page_authoring_round_trips() {
    let mut edit = MutableDocument::new(open_mutable());
    edit.set_developer_extensions(&[extension("ADBE", Some("1.7"), Some(8))])
        .expect("extensions");
    edit.set_output_intents(&[intent()]).expect("intents");
    edit.attach_file_to_document("doc.bin", b"payload", Some("Doc file"), Some("Source"))
        .expect("catalog af");
    edit.set_page_transition(0, Some("Fade"), Some(2.0))
        .expect("transition");
    edit.set_page_duration(1, Some(3.5)).expect("duration");
    edit.set_page_tab_order(0, Some("R")).expect("tabs");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved).expect("reopen");
    let extensions = reopened.extensions().expect("extensions");
    assert_eq!(extensions.len(), 1);
    assert_eq!(extensions[0].developer, "ADBE");
    assert_eq!(extensions[0].extension_level, Some(8));
    let intents = reopened.output_intents().expect("intents");
    assert_eq!(
        reopened
            .output_intent_profile(&intents[0])
            .expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );
    let associated = reopened.associated_files().expect("associated");
    assert_eq!(associated[0].0, None);
    assert_eq!(associated[0].1.filename.as_deref(), Some("doc.bin"));
    assert_eq!(
        reopened
            .associated_file_data(&associated[0].1)
            .expect("data"),
        b"payload"
    );
    assert_eq!(
        reopened
            .page_transition(0)
            .expect("transition")
            .and_then(|t| t.style),
        Some("Fade".to_owned())
    );
    assert_eq!(reopened.page_duration(1).expect("duration"), Some(3.5));
    assert_eq!(
        reopened.page_tab_order(0).expect("order").as_deref(),
        Some("R")
    );

    let mut edit = MutableDocument::new(open_mutable());
    edit.set_output_intents(&[intent()]).expect("intents");
    assert!(edit.set_output_intents(&[]).is_ok());
    assert!(edit.set_developer_extensions(&[]).is_ok());
    assert!(edit.attach_file_to_document("", b"x", None, None).is_err());
    assert!(edit.set_page_transition(0, Some("Nope"), None).is_err());
    assert!(edit.set_page_transition(9, Some("Fade"), None).is_err());
    assert!(edit.set_page_tab_order(0, Some("Z")).is_err());
    let cleared = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert!(cleared.output_intents().expect("intents").is_empty());
    assert!(cleared.extensions().expect("extensions").is_empty());
    assert!(cleared.page_transition(0).expect("transition").is_none());
}
