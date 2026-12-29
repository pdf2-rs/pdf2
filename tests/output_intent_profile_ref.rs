//! Read, authoring and refusal tests for `/DestOutputProfileRef`
//! (§14.11.5 Table 402).

use pdf2::{
    Document, DocumentBuilder, Error, MutableDocument, OutputIntentEntry,
    OutputIntentProfileRefEntry, Rect,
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

fn with_ref_entry(ref_dict: &str) -> Vec<u8> {
    let catalog = format!(
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (FOGRA39) /Info (Press) /DestOutputProfileRef {ref_dict} >> ] >>"
    );
    pdf(&[
        &catalog,
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ])
}

fn open_mutable() -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]))
    .expect("opens")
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

fn reference() -> OutputIntentProfileRefEntry {
    OutputIntentProfileRefEntry {
        checksum: Some(vec![
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ]),
        colorant_table: vec![
            "Cyan".to_owned(),
            "Magenta".to_owned(),
            "Yellow".to_owned(),
            "Black".to_owned(),
        ],
        icc_version: Some(vec![0x04, 0x30, 0x00, 0x00]),
        profile_cs: Some("CMYK".to_owned()),
        profile_name: Some("Coated FOGRA39".to_owned()),
        urls: vec!["https://example.test/profiles/fogra39.icc".to_owned()],
    }
}

fn assert_reference_matches(refs: &[Option<pdf2::OutputIntentProfileRef>]) {
    assert_eq!(refs.len(), 1);
    let reference = refs[0].as_ref().expect("profile reference");
    assert_eq!(
        reference.checksum.as_deref(),
        Some(
            &[
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff
            ][..]
        )
    );
    assert_eq!(
        reference.colorant_table,
        ["Cyan", "Magenta", "Yellow", "Black"]
    );
    assert_eq!(reference.icc_version.as_deref(), Some(&[4, 0x30, 0, 0][..]));
    assert_eq!(reference.profile_cs.as_deref(), Some("CMYK"));
    assert_eq!(reference.profile_name.as_deref(), Some("Coated FOGRA39"));
    assert_eq!(
        reference.urls,
        ["https://example.test/profiles/fogra39.icc"]
    );
}

#[test]
fn output_intent_profile_ref_reads_table_402_fields() {
    let bytes = with_ref_entry(
        "<< /CheckSum <00112233445566778899AABBCCDDEEFF> /ColorantTable [/Cyan /Magenta /Yellow /Black] /ICCVersion <04300000> /ProfileCS (CMYK) /ProfileName (Coated FOGRA39) /URLs [<< /Type /Filespec /FS /URL /F (https://example.test/profiles/fogra39.icc) >>] >>",
    );
    let document = Document::open(bytes).expect("opens");
    let intents = document.output_intents().expect("intents");
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0].subtype, "GTS_PDFA1");
    assert_eq!(intents[0].destination_profile, None);
    let refs = document.output_intent_profile_refs().expect("profile refs");
    assert_reference_matches(&refs);
    assert!(
        document
            .output_intent_profile_ref(0)
            .expect("by index")
            .is_some()
    );
    assert!(
        document
            .output_intent_profile_ref(1)
            .expect("missing index")
            .is_none()
    );

    let plain = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /S /GTS_PDFA1 >>] >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]))
    .expect("opens");
    assert_eq!(
        plain.output_intent_profile_refs().expect("refs"),
        vec![None]
    );
    assert!(plain.output_intent_profile_ref(0).expect("ref").is_none());
}

#[test]
fn output_intent_profile_ref_malformed_shapes_are_refused() {
    let cases: &[(&str, &str)] = &[
        (
            "42",
            "an output intent /DestOutputProfileRef must be a dictionary",
        ),
        (
            "(not a dict)",
            "an output intent /DestOutputProfileRef must be a dictionary",
        ),
        (
            "<< /CheckSum 42 >>",
            "an output intent profile /CheckSum must be a 16-byte string",
        ),
        (
            "<< /CheckSum (short) >>",
            "an output intent profile /CheckSum must be a 16-byte string",
        ),
        (
            "<< /ICCVersion (123) >>",
            "an output intent profile /ICCVersion must be a four-byte string",
        ),
        (
            "<< /ProfileCS (RGB) >>",
            "an output intent profile /ProfileCS must be a four-byte ASCII string",
        ),
        (
            "<< /ProfileName 42 >>",
            "an output intent profile /ProfileName must be a text string",
        ),
        (
            "<< /ColorantTable (Cyan) >>",
            "an output intent profile /ColorantTable must be an array",
        ),
        (
            "<< /ColorantTable [/Cyan 42] >>",
            "an output intent profile /ColorantTable must hold non-empty name objects",
        ),
        (
            "<< /URLs (https://example.test/) >>",
            "an output intent profile /URLs must be an array",
        ),
        (
            "<< /URLs [] >>",
            "an output intent profile /URLs must not be empty",
        ),
        (
            "<< /URLs [42] >>",
            "a /DestOutputProfileRef /URLs entry must be a dictionary",
        ),
        (
            "<< /URLs [<< /FS /URL >>] >>",
            "a /DestOutputProfileRef /URLs entry /F must be a text string",
        ),
        (
            "<< /URLs [<< /FS /Embedded /F (https://example.test/) >>] >>",
            "a /DestOutputProfileRef /URLs entry /FS must be URL",
        ),
        (
            "<< /URLs [<< /FS /URL /F (not-a-url) >>] >>",
            "a /DestOutputProfileRef /URLs entry /F must be an RFC 3986 URL",
        ),
        (
            "<< /URLs [<< /FS /URL /F (https://example.test/%zz) >>] >>",
            "a /DestOutputProfileRef /URLs entry /F must be an RFC 3986 URL",
        ),
    ];
    for (entry, expected) in cases {
        let error = Document::open(with_ref_entry(entry))
            .expect("opens")
            .output_intent_profile_refs()
            .expect_err("refused");
        let message = format!("{error:?}");
        assert!(
            message.contains(expected),
            "case `{entry}` gave `{message}`, expected `{expected}`"
        );
    }
}

#[test]
fn output_intent_profile_ref_oversized_values_are_refused() {
    let entries = (0..4097)
        .map(|index| format!("/K{index} 0"))
        .collect::<Vec<_>>()
        .join(" ");
    let error = Document::open(with_ref_entry(&format!("<< {entries} >>")))
        .expect("opens")
        .output_intent_profile_refs()
        .expect_err("oversized dictionary");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "/DestOutputProfileRef dictionary entries",
            limit: 4096,
        }
    ));

    let urls = (0..4097)
        .map(|index| format!("<< /FS /URL /F (https://example.test/{index}.icc) >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let error = Document::open(with_ref_entry(&format!("<< /URLs [{urls}] >>")))
        .expect("opens")
        .output_intent_profile_refs()
        .expect_err("oversized URLs");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "/DestOutputProfileRef /URLs entries",
            limit: 4096,
        }
    ));
}

#[test]
fn mutable_document_authors_preserves_and_clears_profile_ref() {
    let mut edit = MutableDocument::new(open_mutable());
    edit.set_output_intents(&[intent()]).expect("intents");
    edit.set_output_intent_profile_ref(0, &reference())
        .expect("set ref");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let intents = reopened.output_intents().expect("intents");
    assert_eq!(intents[0].subtype, "GTS_PDFA1");
    assert_eq!(intents[0].info.as_deref(), Some("Press profile"));
    assert!(
        reopened
            .output_intent_profile(&intents[0])
            .expect("profile")
            .is_some()
    );
    assert_reference_matches(&reopened.output_intent_profile_refs().expect("refs"));

    let before = edit.save_incremental().expect("before refusal");
    let mut bad = reference();
    bad.urls = vec!["not-a-url".to_owned()];
    let error = edit
        .set_output_intent_profile_ref(0, &bad)
        .expect_err("bad URL refused");
    assert!(format!("{error:?}").contains("RFC 3986 URL"));
    let mut bad = reference();
    bad.checksum = Some(vec![0; 15]);
    assert!(edit.set_output_intent_profile_ref(0, &bad).is_err());
    let mut bad = reference();
    bad.profile_cs = Some("RG".to_owned());
    assert!(edit.set_output_intent_profile_ref(0, &bad).is_err());
    assert_eq!(edit.save_incremental().expect("unchanged"), before);
    assert!(edit.set_output_intent_profile_ref(5, &reference()).is_err());

    edit.clear_output_intent_profile_ref(0).expect("clear");
    let cleared = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        cleared.output_intent_profile_refs().expect("refs"),
        vec![None]
    );
    let intents = cleared.output_intents().expect("intents");
    assert_eq!(intents[0].subtype, "GTS_PDFA1");
    assert_eq!(
        cleared.output_intent_profile(&intents[0]).expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );
    edit.clear_output_intent_profile_ref(0)
        .expect("absent clear");
}

#[test]
fn mutable_document_updates_indirect_output_intent_entry() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /OutputIntent /S /GTS_PDFA1 /Info (Kept) >>",
    ]))
    .expect("opens");
    let mut edit = MutableDocument::new(document);
    edit.set_output_intent_profile_ref(0, &reference())
        .expect("set ref");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let intents = reopened.output_intents().expect("intents");
    assert_eq!(intents[0].info.as_deref(), Some("Kept"));
    assert_reference_matches(&reopened.output_intent_profile_refs().expect("refs"));

    let mut edit = MutableDocument::new(reopened);
    edit.clear_output_intent_profile_ref(0).expect("clear");
    let cleared = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        cleared.output_intent_profile_refs().expect("refs"),
        vec![None]
    );
    assert_eq!(
        cleared.output_intents().expect("intents")[0]
            .info
            .as_deref(),
        Some("Kept")
    );
}

#[test]
fn set_output_intents_with_profile_refs_allows_embedded_and_reference() {
    let mut edit = MutableDocument::new(open_mutable());
    edit.set_output_intents_with_profile_refs(&[intent()], &[Some(reference())])
        .expect("both");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let intents = reopened.output_intents().expect("intents");
    assert!(intents[0].destination_profile.is_some());
    assert_eq!(
        reopened
            .output_intent_profile(&intents[0])
            .expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );
    assert_reference_matches(&reopened.output_intent_profile_refs().expect("refs"));

    let mut edit = MutableDocument::new(open_mutable());
    let before = edit.save_incremental().expect("before");
    assert!(
        edit.set_output_intents_with_profile_refs(&[intent()], &[])
            .is_err()
    );
    assert!(
        edit.set_output_intents_with_profile_refs(&[], &[Some(reference())])
            .is_err()
    );
    let mut bad = reference();
    bad.urls = vec!["::bad".to_owned()];
    assert!(
        edit.set_output_intents_with_profile_refs(&[intent()], &[Some(bad)])
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("unchanged"), before);
}

#[test]
fn document_builder_authors_replaces_and_clears_profile_ref() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 100.0), Vec::new());
    builder
        .set_output_intents_with_profile_refs(&[intent()], &[Some(reference())])
        .expect("set both");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    let intents = reopened.output_intents().expect("intents");
    assert_eq!(
        reopened
            .output_intent_profile(&intents[0])
            .expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );
    assert_reference_matches(&reopened.output_intent_profile_refs().expect("refs"));

    let before = builder.save().expect("before refusal");
    let mut bad = reference();
    bad.urls = vec!["https://example.test/%zz".to_owned()];
    assert!(builder.set_output_intent_profile_ref(0, &bad).is_err());
    assert_eq!(builder.save().expect("unchanged"), before);
    assert!(
        builder
            .set_output_intent_profile_ref(1, &reference())
            .is_err()
    );
    assert!(builder.clear_output_intent_profile_ref(1).is_err());

    builder
        .set_output_intent_profile_ref(0, &reference())
        .expect("replace ref");
    let replaced = Document::open(builder.save().expect("save")).expect("reopen");
    assert_reference_matches(&replaced.output_intent_profile_refs().expect("refs"));

    builder.clear_output_intent_profile_ref(0).expect("clear");
    let cleared = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        cleared.output_intent_profile_refs().expect("refs"),
        vec![None]
    );
    let intents = cleared.output_intents().expect("intents");
    assert_eq!(
        cleared.output_intent_profile(&intents[0]).expect("profile"),
        Some(b"ICC-profile-bytes".to_vec())
    );
    builder
        .clear_output_intent_profile_ref(0)
        .expect("absent clear");
}

#[test]
fn output_intent_profile_ref_aggregate_budget_bounds_shared_refs() {
    let names: String = (0..4096).map(|i| format!("/C{i} ")).collect();
    let intent = format!(
        "<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfileRef << /ColorantTable [{names}] >> >>"
    );
    let shared = vec!["4 0 R"; 17].join(" ");
    let catalog = format!("<< /Type /Catalog /Pages 2 0 R /OutputIntents [{shared}] >>");
    let document = Document::open(pdf(&[
        &catalog,
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        &intent,
    ]))
    .expect("opens");
    let error = document
        .output_intent_profile_refs()
        .expect_err("aggregate");
    match error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "all /DestOutputProfileRef /ColorantTable entries");
            assert_eq!(limit, 65_536);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let selected = document.output_intent_profile_ref(0).expect("entry");
    assert_eq!(selected.expect("ref").colorant_table.len(), 4096);
    let large = format!("{names}/Extra");
    let error = Document::open(with_ref_entry(&format!("<< /ColorantTable [{large}] >>")))
        .expect("opens")
        .output_intent_profile_ref(0)
        .expect_err("oversized direct array");
    match error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "/DestOutputProfileRef /ColorantTable entries");
            assert_eq!(limit, 4096);
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn output_intent_profile_ref_index_parses_only_selected_entry() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R 5 0 R] >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfileRef << /ColorantTable [/Cyan] >> >>",
        "<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfileRef << /ColorantTable [/Magenta] >> >>",
    ]))
    .expect("opens");
    let refs = doc.output_intent_profile_refs().expect("refs");
    let first = refs[0].as_ref().expect("first");
    let second = refs[1].as_ref().expect("second");
    assert_eq!(first.colorant_table, ["Cyan"]);
    assert_eq!(second.colorant_table, ["Magenta"]);
    for (index, reference) in refs.iter().enumerate() {
        let selected = doc.output_intent_profile_ref(index).expect("index");
        assert_eq!(selected.as_ref(), reference.as_ref());
    }
    assert!(
        doc.output_intent_profile_ref(2)
            .expect("past end")
            .is_none()
    );
    assert_eq!(open_mutable().output_intent_profile_ref(0).unwrap(), None);
    let malformed = Document::open(with_ref_entry("<< /CheckSum (short) >>")).expect("opens");
    assert!(malformed.output_intent_profile_ref(0).is_err());
}
