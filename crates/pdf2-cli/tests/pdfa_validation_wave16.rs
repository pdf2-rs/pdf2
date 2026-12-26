//! PDF/A XMP well-formedness and extension-schema validation fixtures.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn check(path: &Path, profile: &str, json: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pdf2"));
    command.args([
        "check",
        path.to_str().expect("utf-8 path"),
        "--profile",
        profile,
    ]);
    if json {
        command.arg("--json");
    }
    command.output().expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_clean(path: &Path, profile: &str, check_name: &str) {
    let output = check(path, profile, false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(!text.contains(check_name), "{text}");
    let json = stdout(&check(path, profile, true));
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(!json.contains(check_name), "{json}");
}

fn assert_finding(path: &Path, profile: &str, clause: &str, check_name: &str) -> String {
    let output = check(path, profile, false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains(check_name), "{text}");
    assert!(text.contains(clause), "{text}");
    let json = stdout(&check(path, profile, true));
    let needle = format!("\"check\":\"{check_name}\",\"clause\":\"{clause}\"");
    assert!(json.contains(&needle), "{json}");
    text
}

fn assert_extension_clauses(path: &Path, profile: &str, clauses: &[&str]) {
    let output = check(path, profile, false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    let json = stdout(&check(path, profile, true));
    for clause in clauses {
        assert!(
            text.contains(&format!("pdfa-xmp-extension ({clause})")),
            "missing {clause} in: {text}"
        );
        assert!(
            json.contains(&format!(
                "\"check\":\"pdfa-xmp-extension\",\"clause\":\"{clause}\""
            )),
            "missing JSON {clause} in: {json}"
        );
    }
}

#[test]
fn malformed_xmp_is_reported_in_text_and_json_for_every_part() {
    assert_clean(
        &fixture("pdfa2b-clean-xmp-syntax.pdf"),
        "pdfa-2b",
        "pdfa-xmp-syntax",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-xmp-syntax.pdf"),
        "pdfa-2b",
        "6.6.2.1-4",
        "pdfa-xmp-syntax",
    );
    assert_finding(
        &fixture("pdfa1b-damaged-xmp-syntax.pdf"),
        "pdfa-1b",
        "6.7.9-1",
        "pdfa-xmp-syntax",
    );
    assert_finding(
        &fixture("pdfa4-damaged-xmp-syntax.pdf"),
        "pdfa-4",
        "6.7.2.1-4",
        "pdfa-xmp-syntax",
    );
    let secondary = assert_finding(
        &fixture("pdfa4-damaged-xmp-secondary-syntax.pdf"),
        "pdfa-4",
        "6.7.2.1-4",
        "pdfa-xmp-syntax",
    );
    assert!(
        secondary.contains("metadata stream object 8"),
        "{secondary}"
    );
}

#[test]
fn clean_extension_schema_accepts_rdf_shorthand_and_namespace_rebinding() {
    for (part, profile) in [(1, "pdfa-1b"), (2, "pdfa-2b"), (3, "pdfa-3b")] {
        assert_clean(
            &fixture(&format!("pdfa{part}b-clean-xmp-extension.pdf")),
            profile,
            "pdfa-xmp-extension",
        );
    }
}

#[test]
fn every_pdf_a1_extension_clause_is_exercised() {
    let required = [
        "6.7.8-3", "6.7.8-4", "6.7.8-5", "6.7.8-6", "6.7.8-7", "6.7.8-8", "6.7.8-9", "6.7.8-10",
        "6.7.8-11", "6.7.8-12", "6.7.8-13", "6.7.8-14", "6.7.8-15", "6.7.8-16", "6.7.8-17",
        "6.7.8-18", "6.7.8-19",
    ];
    assert_extension_clauses(
        &fixture("pdfa1b-damaged-xmp-required.pdf"),
        "pdfa-1b",
        &required,
    );
    assert_extension_clauses(
        &fixture("pdfa1b-damaged-xmp-container.pdf"),
        "pdfa-1b",
        &["6.7.8-2"],
    );
    assert_extension_clauses(
        &fixture("pdfa1b-damaged-xmp-extension.pdf"),
        "pdfa-1b",
        &[
            "6.7.8-1", "6.7.8-3", "6.7.8-4", "6.7.8-10", "6.7.8-14", "6.7.8-17", "6.7.8-18",
        ],
    );
}

#[test]
fn every_pdf_a2_and_a3_extension_clause_is_exercised() {
    let required = [
        "6.6.2.3.3-2",
        "6.6.2.3.3-3",
        "6.6.2.3.3-4",
        "6.6.2.3.3-5",
        "6.6.2.3.3-6",
        "6.6.2.3.3-7",
        "6.6.2.3.3-8",
        "6.6.2.3.3-9",
        "6.6.2.3.3-10",
        "6.6.2.3.3-11",
        "6.6.2.3.3-12",
        "6.6.2.3.3-13",
        "6.6.2.3.3-14",
        "6.6.2.3.3-15",
        "6.6.2.3.3-16",
        "6.6.2.3.3-17",
        "6.6.2.3.3-18",
    ];
    for (part, profile) in [(2, "pdfa-2b"), (3, "pdfa-3b")] {
        assert_extension_clauses(
            &fixture(&format!("pdfa{part}b-damaged-xmp-required.pdf")),
            profile,
            &required,
        );
        assert_extension_clauses(
            &fixture(&format!("pdfa{part}b-damaged-xmp-container.pdf")),
            profile,
            &["6.6.2.3.3-1"],
        );
        assert_extension_clauses(
            &fixture(&format!("pdfa{part}b-damaged-xmp-extension.pdf")),
            profile,
            &[
                "6.6.2.3.2-1",
                "6.6.2.3.3-2",
                "6.6.2.3.3-3",
                "6.6.2.3.3-9",
                "6.6.2.3.3-13",
                "6.6.2.3.3-16",
                "6.6.2.3.3-17",
            ],
        );
    }
}

#[test]
fn pdfa4_dispatches_syntax_but_not_extension_schema_rules() {
    assert_clean(
        &fixture("pdfa4-damaged-xmp-extension.pdf"),
        "pdfa-4",
        "pdfa-xmp-extension",
    );
}

#[test]
fn pdfa1_filter_ban_covers_a_non_catalog_metadata_stream() {
    let text = assert_finding(
        &fixture("pdfa1b-damaged-xmp-filter.pdf"),
        "pdfa-1b",
        "6.7.2-2",
        "pdfa-metadata-stream",
    );
    assert!(text.contains("metadata stream object 8"), "{text}");
    assert!(!text.contains("metadata stream object 7 carries"), "{text}");
}

#[test]
fn existing_clean_metadata_fixtures_stay_clean() {
    assert_clean(
        &fixture("pdfa2b-clean-ident-schema.pdf"),
        "pdfa-2b",
        "pdfa-xmp",
    );
    assert_clean(
        &fixture("pdfa2b-clean-xmp-encoding.pdf"),
        "pdfa-2b",
        "pdfa-xmp",
    );
    assert_clean(&fixture("pdfa4-clean-catalog.pdf"), "pdfa-4", "pdfa-xmp");
}
