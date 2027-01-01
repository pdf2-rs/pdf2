//! Optional-content groups with `/Usage` read in one pass (§8.11.4.4).

use pdf2::{
    Document, ObjectId, OptionalContentBaseState, OptionalContentCreatorInfo,
    OptionalContentGroupWithUsage, OptionalContentUsage, OptionalContentUsageState,
    OptionalContentWithUsage,
};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

fn properties_pdf(properties: Option<&str>, groups: &[&str]) -> Vec<u8> {
    let properties_id = 4 + groups.len();
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /OCProperties {properties_id} 0 R >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_string(),
    ];
    objects.extend(groups.iter().map(|group| (*group).to_string()));
    objects.push(
        properties
            .unwrap_or("<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>")
            .to_string(),
    );
    build_pdf(&objects)
}

#[test]
fn groups_with_usage_match_separate_readers() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Full) /Usage << /View << /ViewState /OFF >> /Print << /PrintState /ON >> /Export << /ExportState /OFF >> /CreatorInfo << /Creator (Author App) /Producer (PDF Maker) /CreationDate (D:20261229120000Z) >> /Language (en-US) /PageElement (Figure 1) >> >>".into(),
        "<< /Type /OCG /Name (Minimal) /Usage << /CreatorInfo << /Creator (Only Creator) >> >> >>".into(),
        "<< /Type /OCG /Name (NoUsage) /Intent [/Design /View] >>".into(),
        "<< /OCGs [4 0 R 5 0 R 6 0 R 4 0 R] /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>".into(),
    ]);
    let document = Document::open(pdf).expect("opens");

    let combined = document
        .optional_content_with_usage()
        .expect("read combined")
        .expect("properties");
    let content = document
        .optional_content()
        .expect("read content")
        .expect("properties");

    assert_eq!(combined.base_state, content.base_state);
    assert_eq!(combined.on, content.on);
    assert_eq!(combined.off, content.off);
    assert_eq!(combined.groups.len(), content.groups.len());
    assert_eq!(
        combined.groups.len(),
        3,
        "the repeated /OCGs entry is deduplicated"
    );

    for (entry, group) in combined.groups.iter().zip(&content.groups) {
        assert_eq!(&entry.group, group);
        let usage = document
            .optional_content_group_usage(group.id)
            .expect("read usage");
        assert_eq!(entry.usage, usage);
    }
    assert_eq!(
        combined.groups[0],
        OptionalContentGroupWithUsage {
            group: content.groups[0].clone(),
            usage: Some(OptionalContentUsage {
                view_state: OptionalContentUsageState::Off,
                print_state: OptionalContentUsageState::On,
                export_state: OptionalContentUsageState::Off,
                creator_info: Some(OptionalContentCreatorInfo {
                    creator: "Author App".into(),
                    producer: Some("PDF Maker".into()),
                    creation_date: Some("D:20261229120000Z".into()),
                }),
                language: Some("en-US".into()),
                page_element: Some("Figure 1".into()),
            }),
        }
    );
    assert_eq!(combined.groups[2].usage, None);
    assert!(!combined.groups[0].group.visible_by_default);
    assert!(combined.groups[1].group.visible_by_default);
    assert!(!combined.groups[2].group.visible_by_default);
}

#[test]
fn configured_visibility_and_no_configuration_visibility() {
    let configured = properties_pdf(
        Some("<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /OFF [4 0 R] >> >>"),
        &[
            "<< /Type /OCG /Name (UsageOff) /Usage << /View << /ViewState /OFF >> >> >>",
            "<< /Type /OCG /Name (Plain) >>",
        ],
    );
    let document = Document::open(configured).expect("opens");
    let combined = document
        .optional_content_with_usage()
        .expect("read combined")
        .expect("properties");
    assert!(!combined.groups[0].group.visible_by_default);
    assert!(combined.groups[1].group.visible_by_default);

    let no_config = properties_pdf(
        Some("<< /OCGs [4 0 R] >>"),
        &["<< /Type /OCG /Name (UsageOff) /Usage << /View << /ViewState /OFF >> >> >>"],
    );
    let document = Document::open(no_config).expect("opens");
    let combined = document
        .optional_content_with_usage()
        .expect("read combined")
        .expect("properties");
    let content = document
        .optional_content()
        .expect("read content")
        .expect("properties");
    assert_eq!(
        combined.groups[0]
            .usage
            .as_ref()
            .map(|usage| usage.view_state),
        Some(OptionalContentUsageState::Off)
    );
    assert!(
        combined.groups[0].group.visible_by_default,
        "without /D the default configuration read skips the /Usage view check"
    );
    assert_eq!(combined.groups[0].group, content.groups[0]);
    assert_eq!(combined.base_state, OptionalContentBaseState::On);
}

#[test]
fn absent_properties_return_none() {
    let no_properties = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]);
    assert_eq!(
        Document::open(no_properties)
            .expect("opens")
            .optional_content_with_usage()
            .expect("read"),
        None
    );

    let null_properties = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties null >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]);
    assert_eq!(
        Document::open(null_properties)
            .expect("opens")
            .optional_content_with_usage()
            .expect("read"),
        None
    );
}

#[test]
fn malformed_usage_is_refused_while_optional_content_stays_lenient() {
    let pdf = properties_pdf(
        Some("<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /ON [4 0 R 5 0 R] >> >>"),
        &[
            "<< /Type /OCG /Name (BadState) /Usage << /Print << /PrintState /Maybe >> >> >>",
            "<< /Type /OCG /Name (Usage) /Usage << /View << /ViewState /OFF >> >> >>",
        ],
    );
    let document = Document::open(pdf).expect("opens");
    assert!(
        document
            .optional_content()
            .expect("lenient content")
            .is_some(),
        "optional_content ignores malformed usage dictionaries"
    );
    let combined = document.optional_content_with_usage().expect_err("refused");
    let separate = document
        .optional_content_group_usage(ObjectId::new(4, 0))
        .expect_err("refused");
    assert_eq!(format!("{combined}"), format!("{separate}"));
}

#[test]
fn configuration_errors_take_precedence_over_usage_errors() {
    let pdf = properties_pdf(
        Some("<< /OCGs [4 0 R] /D << /BaseState /Sideways /ON [4 0 R] >> >>"),
        &["<< /Type /OCG /Name (BadState) /Usage << /View << /ViewState /Maybe >> >> >>"],
    );
    let document = Document::open(pdf).expect("opens");
    let combined = document.optional_content_with_usage().expect_err("refused");
    let content = document.optional_content().expect_err("refused");
    assert_eq!(format!("{combined}"), format!("{content}"));
    assert!(format!("{combined}").contains("BaseState"));
}

#[test]
fn indirect_group_object_keeps_lenient_visibility_and_refuses_usage() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "5 0 R".into(),
        "<< /Type /OCG /Name (Alias) /Usage << /View << /ViewState /OFF >> >> >>".into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
    ]);
    let document = Document::open(pdf).expect("opens");
    let content = document
        .optional_content()
        .expect("read content")
        .expect("properties");
    assert!(
        content.groups[0].visible_by_default,
        "the existing read only sees a direct group dictionary"
    );
    let combined = document.optional_content_with_usage().expect_err("refused");
    let separate = document
        .optional_content_group_usage(ObjectId::new(4, 0))
        .expect_err("refused");
    assert_eq!(format!("{combined}"), format!("{separate}"));
}

#[test]
fn combined_type_reports_configuration_fields() {
    let pdf = properties_pdf(
        Some("<< /OCGs [4 0 R] /D << /BaseState /Unchanged /OFF [4 0 R] >> >>"),
        &["<< /Type /OCG /Name (Layer) >>"],
    );
    let document = Document::open(pdf).expect("opens");
    let combined = document
        .optional_content_with_usage()
        .expect("read")
        .expect("properties");
    assert_eq!(
        combined,
        OptionalContentWithUsage {
            groups: combined.groups.clone(),
            base_state: OptionalContentBaseState::Unchanged,
            on: Vec::new(),
            off: vec![ObjectId::new(4, 0)],
        }
    );
    assert!(!combined.groups[0].group.visible_by_default);
}
