//! Tests for the PDF/A-4 catalog/output-intent, XMP namespace, CIDToGIDMap
//! and PDF/A-1b /Info key clauses.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn check(path: &Path, profile: &str, json: bool) -> Output {
    let mut command = binary();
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

#[test]
fn pdfa4_damaged_catalog_reports_perms_output_intent_ref_and_xmp_namespace() {
    let path = fixture("pdfa4-damaged-catalog.pdf");
    let output = check(&path, "pdfa-4", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa4-perms (6.1.11)",
        "/Bogus",
        "pdfa-output-intent (6.2.3)",
        "/DestOutputProfileRef",
        "pdfa-xmp (6.7.3)",
        "http://www.aiim.org/pdfa/ns/id/",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-4", true));
    for needle in [
        "\"check\":\"pdfa4-perms\",\"clause\":\"6.1.11\"",
        "\"check\":\"pdfa-output-intent\",\"clause\":\"6.2.3\"",
        "\"check\":\"pdfa-xmp\",\"clause\":\"6.7.3\"",
    ] {
        assert!(json.contains(needle), "missing {needle} in JSON: {json}");
    }
    // The new catalog clauses belong to PDF/A-4 only.
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(!pdfa2.contains("pdfa4-perms"), "{pdfa2}");
    assert!(!pdfa2.contains("DestOutputProfileRef"), "{pdfa2}");
}

#[test]
fn pdfa4_damaged_cidtogid_fixture_reports_the_cid_to_gid_map_clause() {
    let path = fixture("pdfa4-damaged-cidtogid.pdf");
    let output = check(&path, "pdfa-4", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-cidmap (6.2.10.3.2)"), "{text}");
    assert!(text.contains("/CIDToGIDMap"), "{text}");
    assert!(!text.contains("pdfa-font"), "{text}");
    let json = stdout(&check(&path, "pdfa-4", true));
    assert!(
        json.contains("\"check\":\"pdfa-cidmap\",\"clause\":\"6.2.10.3.2\""),
        "{json}"
    );

    // PDF/A-2b has no CIDToGIDMap clause in this validator.
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(!pdfa2.contains("pdfa-cidmap"), "{pdfa2}");
}

#[test]
fn pdfa4_clean_catalog_fixture_has_no_findings() {
    let path = fixture("pdfa4-clean-catalog.pdf");
    let output = check(&path, "pdfa-4", false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("no structural findings"), "{text}");
    for check_name in [
        "pdfa4-perms",
        "pdfa-output-intent",
        "pdfa-xmp",
        "pdfa-cidmap",
        "pdfa-font",
    ] {
        assert!(
            !text.contains(check_name),
            "unexpected {check_name} in: {text}"
        );
    }
    let json = stdout(&check(&path, "pdfa-4", true));
    assert!(json.contains("\"ok\":true"), "{json}");
}

#[test]
fn pdfa1b_damaged_info_keys_reports_non_standard_keys_only_for_pdfa1() {
    let path = fixture("pdfa1b-damaged-info-keys.pdf");
    let output = check(&path, "pdfa-1b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-info (6.7.3)"), "{text}");
    assert!(text.contains("/CustomKey"), "{text}");
    assert!(!text.contains("pdfa-info-sync"), "{text}");
    let json = stdout(&check(&path, "pdfa-1b", true));
    assert!(
        json.contains("\"check\":\"pdfa-info\",\"clause\":\"6.7.3\""),
        "{json}"
    );
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(!pdfa2.contains("pdfa-info (6.7.3)"), "{pdfa2}");
}
