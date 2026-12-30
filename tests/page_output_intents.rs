//! Per-page `/OutputIntents` override (§14.11.2 Table 30 / Table 31).

use pdf2::{Document, Error, MutableDocument, Object, OutputIntent, OutputIntentEntry, PdfString};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn entry(subtype: &str, identifier: &str) -> OutputIntentEntry {
    OutputIntentEntry {
        subtype: subtype.to_owned(),
        output_condition_identifier: Some(identifier.to_owned()),
        output_condition: Some("Coated FOGRA39".to_owned()),
        registry_name: Some("http://www.color.org".to_owned()),
        info: Some("Press profile".to_owned()),
        profile: None,
        profile_components: None,
    }
}

fn page_with_override_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Catalog) >> ] >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /OutputIntents [ << /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (PageOverride) /OutputCondition (Coated FOGRA39) /RegistryName (http://www.color.org) /Info (Page info) /DestOutputProfile 6 0 R >> ] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /OutputIntents null >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /CustomKey (keep) /Rotate 90 >>".into(),
        "<< /N 3 /Length 3 >>\nstream\nabc\nendstream".into(),
    ])
}

#[test]
fn page_output_intents_reads_override_without_touching_catalog() {
    let document = open(&page_with_override_pdf());
    let catalog = document.output_intents().expect("catalog intents");
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].subtype, "GTS_PDFA1");
    assert_eq!(
        catalog[0].output_condition_identifier.as_deref(),
        Some("Catalog")
    );

    let page = document
        .page_output_intents(0)
        .expect("page intents")
        .expect("page 0 has override");
    assert_eq!(
        page,
        vec![OutputIntent {
            subtype: "GTS_PDFX".into(),
            output_condition_identifier: Some("PageOverride".into()),
            output_condition: Some("Coated FOGRA39".into()),
            registry_name: Some("http://www.color.org".into()),
            info: Some("Page info".into()),
            destination_profile: page[0].destination_profile,
        }]
    );
    assert!(page[0].destination_profile.is_some());
    assert_eq!(
        document
            .output_intent_profile(&page[0])
            .expect("profile decodes"),
        Some(b"abc".to_vec())
    );

    assert_eq!(document.page_output_intents(1).expect("null page"), None);
    assert_eq!(document.page_output_intents(2).expect("absent page"), None);
    assert!(document.page_output_intents(3).is_err());

    // Reading page overrides leaves the catalog's own list unchanged.
    assert_eq!(document.output_intents().expect("catalog again"), catalog);
}

#[test]
fn page_output_intents_authoring_round_trips_and_clears() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /S /GTS_PDFA1 /OutputConditionIdentifier (Catalog) >> ] >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /CustomKey (keep) /Rotate 90 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /CustomKey (second) >>".into(),
    ]);
    let mut edit = MutableDocument::new(open(&base));
    let mut first = entry("GTS_PDFX", "FOGRA39");
    first.profile = Some(b"ICC-profile-bytes".to_vec());
    first.profile_components = Some(4);
    edit.set_page_output_intents(0, core::slice::from_ref(&first))
        .expect("sets page 0 override");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.output_intents().expect("catalog").len(),
        1,
        "catalog override list stays untouched"
    );
    assert_eq!(
        saved.output_intents().expect("catalog")[0].subtype,
        "GTS_PDFA1"
    );
    let read = saved
        .page_output_intents(0)
        .expect("reads page 0")
        .expect("page 0 override");
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].subtype, "GTS_PDFX");
    assert_eq!(
        read[0].output_condition_identifier.as_deref(),
        Some("FOGRA39")
    );
    assert!(read[0].destination_profile.is_some());
    assert_eq!(
        saved.output_intent_profile(&read[0]).expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );
    assert_eq!(saved.page_output_intents(1).expect("page 1"), None);
    let page = saved.page(0).expect("page 0");
    let dict = saved
        .get_object(page.id.expect("indirect page"))
        .expect("page object");
    let dict = dict.as_dict().expect("page dictionary");
    assert_eq!(
        dict.get(b"CustomKey")
            .and_then(Object::as_string)
            .map(PdfString::text_value),
        Some("keep".into())
    );
    assert_eq!(page.rotate, 90);

    // Update page 0 and set page 1, then clear page 0.
    let mut edit = MutableDocument::new(saved);
    let replacement = entry("ISO_PDFE1", "Page FOGRA");
    edit.set_page_output_intents(0, core::slice::from_ref(&replacement))
        .expect("updates page 0");
    edit.set_page_output_intents(1, &[entry("GTS_PDFA1", "Second Page")])
        .expect("sets page 1");
    let saved = open(&edit.save_incremental().expect("saves"));
    let updated = saved
        .page_output_intents(0)
        .expect("reads page 0")
        .expect("page 0 override");
    assert_eq!(updated[0].subtype, "ISO_PDFE1");
    assert_eq!(
        updated[0].output_condition_identifier.as_deref(),
        Some("Page FOGRA")
    );
    assert_eq!(
        saved
            .page_output_intents(1)
            .expect("reads page 1")
            .expect("page 1 override")[0]
            .subtype,
        "GTS_PDFA1"
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_output_intents(0).expect("clears page 0");
    let cleared = open(&edit.save_incremental().expect("saves"));
    assert_eq!(cleared.page_output_intents(0).expect("page 0"), None);
    assert_eq!(
        cleared
            .page_output_intents(1)
            .expect("page 1")
            .expect("page 1 override")[0]
            .output_condition_identifier
            .as_deref(),
        Some("Second Page")
    );
    assert_eq!(
        cleared.output_intents().expect("catalog")[0].subtype,
        "GTS_PDFA1"
    );
    let page = cleared.page(0).expect("page 0");
    let dict = cleared
        .get_object(page.id.expect("indirect page"))
        .expect("page object");
    let dict = dict.as_dict().expect("page dictionary");
    assert_eq!(
        dict.get(b"CustomKey")
            .and_then(Object::as_string)
            .map(PdfString::text_value),
        Some("keep".into())
    );
    assert_eq!(page.rotate, 90);

    // An empty slice also clears the page override.
    let mut edit = MutableDocument::new(cleared);
    edit.set_page_output_intents(1, &[])
        .expect("empty slice clears page 1");
    let final_doc = open(&edit.save_incremental().expect("saves"));
    assert_eq!(final_doc.page_output_intents(1).expect("page 1"), None);

    // Clearing an absent override is a no-op.
    let mut edit = MutableDocument::new(final_doc);
    edit.clear_page_output_intents(1)
        .expect("clearing absent override succeeds");
}

#[test]
fn page_output_intents_rejects_malformed_entries_and_arrays() {
    let cases = [
        (
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /OutputIntents << /S /GTS_PDFA1 >> >>",
            "non-array",
        ),
        (
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /OutputIntents [ 4 ] >>",
            "non-dictionary entry",
        ),
    ];
    for (page, label) in cases {
        let bytes = pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            page.into(),
        ]);
        let document = open(&bytes);
        assert!(
            matches!(
                document.page_output_intents(0),
                Err(Error::Malformed { .. })
            ),
            "expected malformed error for {label}"
        );
    }

    // A direct page array past the cap is rejected before resolution.
    let entries = vec!["<< /S /GTS_PDFA1 >>"; 4097].join(" ");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /OutputIntents [{entries}] >>"
        ),
    ]);
    let document = open(&bytes);
    assert!(matches!(
        document.page_output_intents(0),
        Err(Error::TooMany {
            what: "/OutputIntents entries",
            limit: 4096
        })
    ));

    // A page override dictionary past the entry cap is also rejected.
    let fields: String = (0..4097)
        .map(|index| format!("/K{index} 0 "))
        .collect::<String>();
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /OutputIntents [ << /S /GTS_PDFA1 {fields}>> ] >>"
        ),
    ]);
    let document = open(&bytes);
    assert!(matches!(
        document.page_output_intents(0),
        Err(Error::TooMany {
            what: "/OutputIntents entry dictionary entries",
            limit: 4096
        })
    ));
}

#[test]
fn page_output_intents_setter_validates_before_mutating() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /S /GTS_PDFA1 >> ] >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]);
    let mut edit = MutableDocument::new(open(&bytes));

    let mut bad = entry("", "EmptySubtype");
    assert!(
        edit.set_page_output_intents(0, core::slice::from_ref(&bad))
            .is_err()
    );
    bad.subtype = "GTS_PDFX".into();
    bad.profile = Some(b"x".to_vec());
    bad.profile_components = None;
    assert!(
        edit.set_page_output_intents(0, core::slice::from_ref(&bad))
            .is_err()
    );
    bad.profile = Some(Vec::new());
    bad.profile_components = Some(3);
    assert!(
        edit.set_page_output_intents(0, core::slice::from_ref(&bad))
            .is_err()
    );
    assert!(
        edit.set_page_output_intents(1, &[entry("GTS_PDFX", "x")])
            .is_err()
    );

    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_output_intents(0).expect("page 0"), None);
    assert_eq!(
        saved.output_intents().expect("catalog")[0].subtype,
        "GTS_PDFA1"
    );
    let mut edit = MutableDocument::new(saved);
    assert!(edit.clear_page_output_intents(1).is_err());
    assert!(edit.set_page_output_intents(1, &[]).is_err());
}
