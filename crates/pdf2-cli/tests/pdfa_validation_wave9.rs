//! Tests for wave-9 PDF/A clause groups: prohibited presentation/catalog keys,
//! rendering intents, XMP UTF-8 encoding, embedded PDF/A compliance and
//! implementation limits. Each group has a clean control and a damaged fixture.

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
fn prohibited_presentation_and_requirements_keys() {
    assert_clean(
        &fixture("pdfa2b-clean-prohibited.pdf"),
        "pdfa-2b",
        "pdfa-prohibited",
    );
    let path = fixture("pdfa2b-damaged-prohibited.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-prohibited (6.10)",
        "/AlternatePresentations",
        "/PresSteps",
        "pdfa-prohibited (6.11)",
        "/Requirements",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    for needle in [
        "\"check\":\"pdfa-prohibited\",\"clause\":\"6.10\"",
        "\"check\":\"pdfa-prohibited\",\"clause\":\"6.11\"",
    ] {
        assert!(json.contains(needle), "missing {needle} in JSON: {json}");
    }
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-prohibited (6.11)"), "{pdfa4}");
    assert!(pdfa4.contains("pdfa-prohibited (6.12)"), "{pdfa4}");
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-prohibited"), "{pdfa1}");
}

#[test]
fn rendering_intents_are_checked_in_content_images_and_extgstate() {
    assert_clean(
        &fixture("pdfa2b-clean-rendering-intent.pdf"),
        "pdfa-2b",
        "pdfa-rendering-intent",
    );
    let path = fixture("pdfa2b-damaged-rendering-intent.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-rendering-intent (6.2.6)",
        "/BogusIntent",
        "/MadeUp",
        "/Wrong",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-rendering-intent\",\"clause\":\"6.2.6\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-rendering-intent (6.2.9)"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(!pdfa4.contains("pdfa-rendering-intent"), "{pdfa4}");
}

#[test]
fn xmp_metadata_streams_must_be_utf8() {
    assert_clean(
        &fixture("pdfa2b-clean-xmp-encoding.pdf"),
        "pdfa-2b",
        "pdfa-xmp-encoding",
    );
    let path = fixture("pdfa2b-damaged-xmp-encoding.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-xmp-encoding (6.6.2.1)"), "{text}");
    assert!(text.contains("metadata stream object 7"), "{text}");
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-xmp-encoding\",\"clause\":\"6.6.2.1\""),
        "{json}"
    );
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-xmp-encoding (6.7.2.1)"), "{pdfa4}");
}

#[test]
fn embedded_files_must_be_pdfa_in_pdfa2_and_pdfa4() {
    assert_clean(
        &fixture("pdfa2b-clean-embedded-compliance.pdf"),
        "pdfa-2b",
        "pdfa-embedded-compliance",
    );
    let path = fixture("pdfa2b-damaged-embedded-compliance.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-embedded-compliance (6.8)"), "{text}");
    assert!(
        text.contains("file specification object 8 /EF /F")
            && text.contains("not an embedded PDF/A-1 or PDF/A-2 document"),
        "{text}"
    );
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-embedded-compliance\",\"clause\":\"6.8\""),
        "{json}"
    );
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-embedded-compliance (6.9)"), "{pdfa4}");
    assert!(pdfa4.contains("PDF/A-1, PDF/A-2 or PDF/A-4"), "{pdfa4}");
    let pdfa3 = stdout(&check(&path, "pdfa-3b", false));
    assert!(!pdfa3.contains("pdfa-embedded-compliance"), "{pdfa3}");
}

#[test]
fn implementation_limits_check_q_nesting_and_page_boxes() {
    assert_clean(
        &fixture("pdfa2b-clean-limits.pdf"),
        "pdfa-2b",
        "pdfa-limits",
    );
    let path = fixture("pdfa2b-damaged-limits.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-limits (6.1.13)",
        "q/Q operators 29 levels deep",
        "/MediaBox is 20000.0x100.0 units",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-limits\",\"clause\":\"6.1.13\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-limits (6.1.12)"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(!pdfa4.contains("pdfa-limits"), "{pdfa4}");
}
