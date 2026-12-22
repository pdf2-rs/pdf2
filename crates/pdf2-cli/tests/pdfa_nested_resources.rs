//! Tests for PDF/A font and PostScript checks inside Form XObject resources,
//! and for the profile-specific PostScript XObject clauses.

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
fn damaged_nested_resources_report_font_and_postscript_xobject_findings() {
    let path = fixture("pdfa2b-damaged-nested.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-font (6.2.11.4.1)"), "{text}");
    assert!(text.contains("pdfa-postscript-xobject (6.2.9)"), "{text}");
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-font\",\"clause\":\"6.2.11.4.1\""),
        "{json}"
    );
    assert!(
        json.contains("\"check\":\"pdfa-postscript-xobject\",\"clause\":\"6.2.9\""),
        "{json}"
    );

    // PDF/A-1 uses the §6.3.4 font and §6.2.7 PostScript clauses.
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-font (6.3.4)"), "{pdfa1}");
    assert!(pdfa1.contains("pdfa-postscript-xobject (6.2.7)"), "{pdfa1}");
}

#[test]
fn clean_nested_form_font_is_not_reported() {
    let path = fixture("pdfa2b-clean-nested.pdf");
    let output = check(&path, "pdfa-2b", false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(!text.contains("pdfa-font"), "{text}");
    assert!(!text.contains("pdfa-postscript-xobject"), "{text}");
}
