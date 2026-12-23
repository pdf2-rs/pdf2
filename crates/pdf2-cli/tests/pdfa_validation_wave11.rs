//! Tests for wave-11 PDF/A clause groups: content-stream operators and
//! resources, UTF-8 names, implementation-limit values and the PDF/A-4
//! ICCBased profile-identity rule. Each group has generated clean and damaged
//! fixtures, checked through the text and JSON CLI output.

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

fn assert_clean(path: &Path, profile: &str, check_name: &str) {
    let output = check(path, profile, false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("no structural findings"), "{text}");
    assert!(!text.contains(check_name), "{text}");
    let json = stdout(&check(path, profile, true));
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(!json.contains(check_name), "{json}");
}

#[test]
fn content_operators_report_undefined_operators_for_each_part() {
    assert_clean(
        &fixture("pdfa2b-clean-operators.pdf"),
        "pdfa-2b",
        "pdfa-content-operator",
    );
    let path = fixture("pdfa2b-damaged-operators.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-content-operator (6.2.2)",
        "NotAnOperator",
        "not defined in ISO 32000",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-content-operator\",\"clause\":\"6.2.2\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-content-operator (6.2.10)"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-content-operator (6.2.2)"), "{pdfa4}");
}

#[test]
fn content_resources_require_a_matching_resource_dictionary() {
    assert_clean(
        &fixture("pdfa2b-clean-resources.pdf"),
        "pdfa-2b",
        "pdfa-content-resource",
    );
    assert_clean(
        &fixture("pdfa4-clean-resources.pdf"),
        "pdfa-4",
        "pdfa-content-resource",
    );

    let path = fixture("pdfa2b-damaged-resources.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-content-resource (6.2.2)",
        "references resource `/GS` in /ExtGState",
        "has no Resources dictionary",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-content-resource\",\"clause\":\"6.2.2\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-content-resource"), "{pdfa1}");

    let path = fixture("pdfa4-damaged-resources.pdf");
    let output = check(&path, "pdfa-4", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-content-resource (6.2.2)",
        "has no /ExtGState entry for it",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-4", true));
    assert!(
        json.contains("\"check\":\"pdfa-content-resource\",\"clause\":\"6.2.2\""),
        "{json}"
    );
}

#[test]
fn utf8_names_check_font_colorant_and_structure_types() {
    assert_clean(
        &fixture("pdfa2b-clean-utf8-names.pdf"),
        "pdfa-2b",
        "pdfa-utf8-names",
    );
    let path = fixture("pdfa2b-damaged-utf8-names.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-utf8-names (6.1.8)",
        "font /BaseFont",
        "font descriptor /FontName",
        "Separation colorant name",
        "structure type /S",
        "not a valid UTF-8 name",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-utf8-names\",\"clause\":\"6.1.8\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-utf8-names"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-utf8-names (6.1.7)"), "{pdfa4}");
}

#[test]
fn value_limits_check_numeric_text_collection_and_devicen_bounds() {
    assert_clean(
        &fixture("pdfa2b-clean-values.pdf"),
        "pdfa-2b",
        "pdfa-value-limits",
    );
    assert_clean(
        &fixture("pdfa1b-clean-values.pdf"),
        "pdfa-1b",
        "pdfa-value-limits",
    );

    let path = fixture("pdfa2b-damaged-values.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-value-limits (6.1.13)",
        "integer 3000000000",
        "limits the absolute value to",
        "forbids real values closer to zero than",
        "limits strings to 32767 bytes",
        "string of 32768 bytes",
        "name of 150 bytes",
        "DeviceN colour space with 33 colorants",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-value-limits\",\"clause\":\"6.1.13\""),
        "{json}"
    );

    let path = fixture("pdfa1b-damaged-values.pdf");
    let output = check(&path, "pdfa-1b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-value-limits (6.1.12)",
        "integer 3000000000",
        "real 40000",
        "string of 70000 bytes",
        "name of 150 bytes",
        "array of 9000 elements",
        "dictionary of 5000 entries",
        "DeviceN colour space with 9 colorants",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-1b", true));
    assert!(
        json.contains("\"check\":\"pdfa-value-limits\",\"clause\":\"6.1.12\""),
        "{json}"
    );
}

#[test]
fn icc_identity_rejects_reused_cmyk_destination_profiles() {
    assert_clean(
        &fixture("pdfa4-clean-icc-identity.pdf"),
        "pdfa-4",
        "pdfa-icc-identity",
    );
    let path = fixture("pdfa4-damaged-icc-identity.pdf");
    let output = check(&path, "pdfa-4", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-icc-identity (6.2.4.2)",
        "identical to the PDF/A OutputIntent /DestOutputProfile",
        "identical to the current transparency blending colour space",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-4", true));
    assert!(
        json.contains("\"check\":\"pdfa-icc-identity\",\"clause\":\"6.2.4.2\""),
        "{json}"
    );
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(!pdfa2.contains("pdfa-icc-identity"), "{pdfa2}");
}
