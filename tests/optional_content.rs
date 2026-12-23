//! Optional content properties (§8.11): group reading, default visibility
//! and malformed-input refusals.

use pdf2::{Document, Error, ObjectId, OptionalContentBaseState};

const FIXTURE: &[u8] = include_bytes!("fixtures/optional-content.pdf");

fn pdf_with_trailer(objects: &[&str], trailer_keys: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} {trailer_keys} >>\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn open(objects: &[&str], trailer_keys: &str) -> Document {
    Document::open(pdf_with_trailer(objects, trailer_keys)).expect("opens")
}

fn catalog_oc(oc_properties: &str) -> Vec<String> {
    vec![
        format!("<< /Type /Catalog /Pages 2 0 R /OCProperties {oc_properties} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_string(),
    ]
}

fn oc_document(objects: &[String], extra: &[&str]) -> Document {
    let mut all: Vec<&str> = objects.iter().map(String::as_str).collect();
    all.extend_from_slice(extra);
    open(&all, "/Root 1 0 R")
}

#[test]
fn fixture_groups_names_intents_and_default_visibility() {
    let document = Document::open(FIXTURE).expect("opens");
    let content = document
        .optional_content()
        .expect("optional content")
        .expect("present");
    assert_eq!(content.base_state, OptionalContentBaseState::On);
    assert_eq!(content.groups.len(), 2);
    let visible = &content.groups[0];
    assert_eq!(visible.id, ObjectId::new(5, 0));
    assert_eq!(visible.name.as_deref(), Some("Visible Layer"));
    assert_eq!(visible.intent, vec![String::from("View")]);
    assert!(visible.visible_by_default);
    let hidden = &content.groups[1];
    assert_eq!(hidden.id, ObjectId::new(6, 0));
    assert_eq!(hidden.name.as_deref(), Some("Hidden Layer"));
    assert_eq!(
        hidden.intent,
        vec![String::from("View"), String::from("Design")]
    );
    assert!(!hidden.visible_by_default);
    assert_eq!(content.on, vec![ObjectId::new(5, 0)]);
    assert_eq!(content.off, vec![ObjectId::new(6, 0)]);
    assert!(content.is_visible(ObjectId::new(5, 0)));
    assert!(!content.is_visible(ObjectId::new(6, 0)));
    assert!(content.is_visible(ObjectId::new(99, 0)));
    assert_eq!(
        document.optional_content_groups().expect("groups"),
        content.groups
    );
}

#[test]
fn absent_properties_and_layers_fixture() {
    let plain = open(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ],
        "/Root 1 0 R",
    );
    assert_eq!(plain.optional_content().expect("read"), None);
    assert!(plain.optional_content_groups().expect("groups").is_empty());

    let layers = Document::open(include_bytes!("fixtures/layers.pdf")).expect("opens");
    let groups = layers.optional_content_groups().expect("groups");
    assert_eq!(groups.len(), 2);
    assert!(groups[0].visible_by_default);
    assert!(!groups[1].visible_by_default);
}

#[test]
fn base_state_and_selected_configuration_control_visibility() {
    let objects = catalog_oc("<< /OCGs [4 0 R 5 0 R] /D << /BaseState /OFF /ON [5 0 R] >> >>");
    let document = oc_document(
        &objects,
        &[
            "<< /Type /OCG /Name (First) >>",
            "<< /Type /OCG /Name (Second) >>",
        ],
    );
    let content = document.optional_content().expect("read").expect("present");
    assert_eq!(content.base_state, OptionalContentBaseState::Off);
    assert!(!content.groups[0].visible_by_default);
    assert!(content.groups[1].visible_by_default);

    let unchanged =
        catalog_oc("<< /OCGs [4 0 R 5 0 R] /D << /BaseState /Unchanged /OFF [5 0 R] >> >>");
    let document = oc_document(
        &unchanged,
        &[
            "<< /Type /OCG /Name (First) >>",
            "<< /Type /OCG /Name (Second) >>",
        ],
    );
    let content = document.optional_content().expect("read").expect("present");
    assert_eq!(content.base_state, OptionalContentBaseState::Unchanged);
    assert!(content.groups[0].visible_by_default);
    assert!(!content.groups[1].visible_by_default);

    // `/Configs` sits beside `/D` in `/OCProperties` (ISO 32000 Table 99);
    // `/D`'s `/AS` selects one of its entries by `/Name`.
    let selected = catalog_oc(
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /ON [4 0 R] /AS /HideFirst >> \
         /Configs [6 0 R] >>",
    );
    let document = oc_document(
        &selected,
        &[
            "<< /Type /OCG /Name (First) >>",
            "<< /Type /OCG /Name (Second) >>",
            "<< /Name (HideFirst) /BaseState /OFF /ON [5 0 R] >>",
        ],
    );
    let content = document.optional_content().expect("read").expect("present");
    assert_eq!(content.base_state, OptionalContentBaseState::Off);
    assert!(!content.groups[0].visible_by_default);
    assert!(content.groups[1].visible_by_default);
}

#[test]
fn as_without_a_matching_config_keeps_the_default() {
    let objects = catalog_oc(
        "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /OFF [5 0 R] /AS /Missing >> \
         /Configs [6 0 R] >>",
    );
    let document = oc_document(
        &objects,
        &[
            "<< /Type /OCG /Name (First) >>",
            "<< /Type /OCG /Name (Second) >>",
            "<< /Name (HideFirst) /BaseState /OFF /ON [5 0 R] >>",
        ],
    );
    let content = document.optional_content().expect("read").expect("present");
    assert_eq!(content.base_state, OptionalContentBaseState::On);
    assert!(content.groups[0].visible_by_default);
    assert!(!content.groups[1].visible_by_default);
}

#[test]
fn malformed_properties_are_refused() {
    let cases = [
        "<< /OCGs [4 0 R] /D << /BaseState /Bogus >> >>",
        "<< /OCGs 4 0 R /D << >> >>",
        "<< /OCGs [<< /Type /OCG /Name (Inline) >>] /D << >> >>",
        "<< /OCGs [4 0 R] /D [1] >>",
        "<< /OCGs [4 0 R] /D << /ON 4 0 R >> >>",
        "<< /OCGs [4 0 R] /D << /OFF [(bad)] >> >>",
    ];
    for case in cases {
        let objects = catalog_oc(case);
        let document = oc_document(&objects, &["<< /Type /OCG /Name (Group) >>"]);
        assert!(
            matches!(document.optional_content(), Err(Error::Malformed { .. })),
            "expected malformed for {case}"
        );
    }
    let objects = catalog_oc("42");
    let document = oc_document(&objects, &[]);
    assert!(matches!(
        document.optional_content(),
        Err(Error::Malformed { .. })
    ));
    let no_ocgs = catalog_oc("<< /D << >> >>");
    let document = oc_document(&no_ocgs, &[]);
    assert!(matches!(
        document.optional_content(),
        Err(Error::Malformed { .. })
    ));
    let bad_name = catalog_oc("<< /OCGs [4 0 R] /D << >> >>");
    let document = oc_document(&bad_name, &["<< /Type /OCG /Name 3 >>"]);
    assert!(matches!(
        document.optional_content(),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn cyclic_and_too_deep_reference_chains_are_refused() {
    let catalog = [
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "4 0 R",
    ];
    let document = open(&catalog, "/Root 1 0 R");
    assert!(matches!(
        document.optional_content(),
        Err(Error::Malformed { .. })
    ));

    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_string(),
    ];
    for number in 4..=38 {
        objects.push(format!("{} 0 R", number + 1));
    }
    objects.push("<< /OCGs [] >>".to_string());
    let document = oc_document(&objects, &[]);
    assert!(matches!(
        document.optional_content(),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn entries_over_4096_are_refused() {
    let mut list = String::from("[");
    for _ in 0..4097 {
        list.push_str("4 0 R ");
    }
    list.push(']');
    let objects = catalog_oc(&format!("<< /OCGs {list} /D << >> >>"));
    let document = oc_document(&objects, &["<< /Type /OCG /Name (Group) >>"]);
    assert!(matches!(
        document.optional_content(),
        Err(Error::TooMany { .. })
    ));

    let mut on = String::from("[");
    for _ in 0..4097 {
        on.push_str("4 0 R ");
    }
    on.push(']');
    let objects = catalog_oc(&format!("<< /OCGs [4 0 R] /D << /ON {on} >> >>"));
    let document = oc_document(&objects, &["<< /Type /OCG /Name (Group) >>"]);
    assert!(matches!(
        document.optional_content(),
        Err(Error::TooMany { .. })
    ));
}
