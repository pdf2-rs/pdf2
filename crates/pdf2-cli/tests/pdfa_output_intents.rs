//! Tests for PDF/A output-intent subtype and shared-profile validation.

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
fn pdfa1b_output_intents_check_subtype_and_shared_profile() {
    let path = fixture("pdfa1b-damaged-output-intents.pdf");
    let output = check(&path, "pdfa-1b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-output-intent (6.2.2)"),
        "output intent findings use §6.2.2: {text}"
    );
    assert!(text.contains("/GTS_PDFA1"), "{text}");
    assert!(text.contains("same indirect /DestOutputProfile"), "{text}");
    let json = stdout(&check(&path, "pdfa-1b", true));
    assert!(
        json.contains("\"check\":\"pdfa-output-intent\",\"clause\":\"6.2.2\""),
        "{json}"
    );

    // PDF/A-2 allows other OutputIntent subtypes, but still requires the
    // shared indirect /DestOutputProfile object (§6.2.3-2).
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(pdfa2.contains("pdfa-output-intent (6.2.3)"), "{pdfa2}");
    assert!(
        pdfa2.contains("same indirect /DestOutputProfile"),
        "{pdfa2}"
    );
    assert!(!pdfa2.contains("GTS_PDFA1"), "{pdfa2}");
}

#[test]
fn single_conforming_output_intent_is_not_reported() {
    let path = fixture("pdfa2b-damaged-graphics.pdf");
    let text = stdout(&check(&path, "pdfa-2b", false));
    assert!(!text.contains("pdfa-output-intent"), "{text}");
}
