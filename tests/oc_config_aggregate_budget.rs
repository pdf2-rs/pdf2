//! Optional-content configuration authoring enforces the same aggregate
//! `/ON` and `/OFF` entry ceiling across every configuration that the reader
//! does, so authored configurations always reopen.

use pdf2::{
    Document, Error, MutableDocument, ObjectId, OptionalContentBaseState,
    OptionalContentConfiguration,
};

const GROUPS: u32 = 4096;

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn groups() -> Vec<ObjectId> {
    (4..4 + GROUPS)
        .map(|number| ObjectId::new(number, 0))
        .collect()
}

fn oc_fixture() -> Vec<u8> {
    let refs: String = groups()
        .iter()
        .map(|id| format!("{} 0 R ", id.number))
        .collect();
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [{refs}] /D << /BaseState /ON >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ];
    for number in 4..4 + GROUPS {
        objects.push(format!("<< /Type /OCG /Name (Group {number}) >>"));
    }
    build_pdf(&objects)
}

fn configuration(name: &str, on: Vec<ObjectId>) -> OptionalContentConfiguration {
    OptionalContentConfiguration {
        name: name.into(),
        base_state: OptionalContentBaseState::On,
        on,
        off: Vec::new(),
    }
}

#[test]
fn configurations_within_the_aggregate_budget_reopen() {
    let mut edit = MutableDocument::new(Document::open(oc_fixture()).expect("opens"));
    let ids = groups();
    let configurations = vec![
        configuration("All On", ids.clone()),
        OptionalContentConfiguration {
            name: "Mixed".into(),
            base_state: OptionalContentBaseState::Off,
            on: ids[..2].to_vec(),
            off: ids[2..5].to_vec(),
        },
    ];
    edit.set_optional_content_configurations(&configurations, Some("Mixed"))
        .expect("set configs");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let read = reopened
        .optional_content_configurations()
        .expect("read configs");
    assert_eq!(read, configurations);
    assert_eq!(
        reopened
            .optional_content_selected_configuration()
            .expect("selected"),
        Some("Mixed".into())
    );
}

#[test]
fn configurations_crossing_the_aggregate_budget_are_refused_before_mutation() {
    let mut edit = MutableDocument::new(Document::open(oc_fixture()).expect("opens"));
    let ids = groups();

    // Exactly 16 * 4096 = 65_536 entries is the accepted ceiling.
    let within: Vec<OptionalContentConfiguration> = (0..16)
        .map(|index| configuration(&format!("Config {index}"), ids.clone()))
        .collect();
    edit.set_optional_content_configurations(&within, None)
        .expect("accepted at the aggregate ceiling");

    // 17 * 4096 = 69_632 entries past the ceiling must be refused, leaving
    // the accepted configurations untouched.
    let crossed: Vec<OptionalContentConfiguration> = (0..17)
        .map(|index| configuration(&format!("Config {index}"), ids.clone()))
        .collect();
    let error = edit
        .set_optional_content_configurations(&crossed, None)
        .expect_err("aggregate configuration entries must be refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "optional content configuration entries",
                limit: 65_536
            }
        ),
        "{error:?}"
    );

    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let read = reopened
        .optional_content_configurations()
        .expect("read configs");
    assert_eq!(read.len(), 16);
    assert_eq!(read, within);
}
