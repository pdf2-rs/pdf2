//! CLI coverage for the standalone PDF 2.0 profile and repeated `--profile`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn check(path: &Path, profiles: &[&str], json: bool) -> Output {
    let mut command = binary();
    command.arg("check").arg(path);
    for profile in profiles {
        command.arg("--profile").arg(profile);
    }
    if json {
        command.arg("--json");
    }
    command.output().expect("spawn pdf2")
}

fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}, stderr: {}",
        stdout(output),
        stderr(output)
    );
}

#[test]
fn standalone_pdf2_applies_each_iso_wave_in_text_and_json() {
    let cases = [
        (
            "pdfa2b-clean-page-labels.pdf",
            "pdfa2b-damaged-page-labels.pdf",
            "pdf2-page-labels",
            "12.4.2",
        ),
        (
            "pdfa2b-clean-annotation-opacity.pdf",
            "pdfa2b-damaged-annotation-opacity.pdf",
            "pdf2-annotation-opacity",
            "12.5.3",
        ),
        (
            "pdfa2b-clean-outline.pdf",
            "pdfa2b-damaged-outline.pdf",
            "pdf2-outline",
            "12.3.3",
        ),
        (
            "pdfa2b-clean-catalog-display.pdf",
            "pdfa2b-damaged-catalog-display.pdf",
            "pdf2-catalog-display",
            "7.7.2",
        ),
    ];

    for (clean, damaged, check_name, clause) in cases {
        let clean_text = check(&fixture(clean), &["pdf2"], false);
        assert_exit(&clean_text, 0);
        let text = stdout(&clean_text);
        assert!(text.contains("no structural findings"), "{clean}: {text}");
        assert!(!text.contains(check_name), "{clean}: {text}");

        let clean_json = check(&fixture(clean), &["pdf2"], true);
        assert_exit(&clean_json, 0);
        let json = stdout(&clean_json);
        assert!(json.contains("\"ok\":true"), "{clean}: {json}");
        assert!(json.contains("\"findings\":[]"), "{clean}: {json}");

        let damaged_text = check(&fixture(damaged), &["pdf2"], false);
        assert_exit(&damaged_text, 1);
        let text = stdout(&damaged_text);
        assert!(
            text.contains(&format!("{check_name} ({clause})")),
            "{damaged}: {text}"
        );
        assert!(
            !text.contains(&format!("pdf2: {check_name}")),
            "single-profile text changed: {text}"
        );

        let damaged_json = check(&fixture(damaged), &["pdf2"], true);
        assert_exit(&damaged_json, 1);
        let json = stdout(&damaged_json);
        assert!(
            json.contains(&format!(
                "{{\"check\":\"{check_name}\",\"clause\":\"{clause}\""
            )),
            "{damaged}: {json}"
        );
        assert!(
            !json.contains("\"profile\":"),
            "single-profile JSON changed: {json}"
        );
    }
}

#[test]
fn repeated_profiles_label_findings_and_aggregate_failure() {
    let path = fixture("pdfa2b-damaged-annotation-opacity.pdf");
    let profiles = ["pdf2", "pdfa-2b"];

    let text_output = check(&path, &profiles, false);
    assert_exit(&text_output, 1);
    let text = stdout(&text_output);
    assert!(
        text.contains("pdf2: pdf2-annotation-opacity (12.5.3)"),
        "{text}"
    );
    assert!(
        text.contains("pdfa-2b: pdf2-annotation-opacity (12.5.3)"),
        "{text}"
    );

    let json_output = check(&path, &profiles, true);
    assert_exit(&json_output, 1);
    let json = stdout(&json_output);
    assert!(json.contains("\"ok\":false"), "{json}");
    assert!(
        json.contains(
            "{\"profile\":\"pdf2\",\"check\":\"pdf2-annotation-opacity\",\"clause\":\"12.5.3\""
        ),
        "{json}"
    );
    assert!(
        json.contains(
            "{\"profile\":\"pdfa-2b\",\"check\":\"pdf2-annotation-opacity\",\"clause\":\"12.5.3\""
        ),
        "{json}"
    );
}

#[test]
fn repeated_profiles_aggregate_success_when_every_profile_is_clean() {
    let path = fixture("pdfa2b-clean-annotation-opacity.pdf");
    let profiles = ["pdf2", "pdfa-2b"];

    let text_output = check(&path, &profiles, false);
    assert_exit(&text_output, 0);
    assert!(
        stdout(&text_output).contains("no structural findings"),
        "{}",
        stdout(&text_output)
    );

    let json_output = check(&path, &profiles, true);
    assert_exit(&json_output, 0);
    let json = stdout(&json_output);
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(json.contains("\"findings\":[]"), "{json}");
}

#[test]
fn any_unknown_profile_is_refused() {
    let output = check(
        &fixture("pdfa2b-clean-annotation-opacity.pdf"),
        &["pdf2", "not-a-profile"],
        false,
    );
    assert_exit(&output, 1);
    assert!(stdout(&output).is_empty(), "{}", stdout(&output));
    let message = stderr(&output);
    assert!(
        message.contains("unknown profile `not-a-profile`"),
        "{message}"
    );
    assert!(message.contains("`pdf2`"), "{message}");
    assert!(message.contains("`pdfa-4`"), "{message}");
}

#[test]
fn check_without_profiles_keeps_its_old_text_and_json() {
    let path = fixture("text.pdf");
    let mut command = binary();
    let text_output = command
        .arg("check")
        .arg(&path)
        .output()
        .expect("spawn pdf2");
    assert_exit(&text_output, 0);
    assert_eq!(
        stdout(&text_output),
        format!("ok: {}: 1 page(s) readable\n", path.display())
    );

    let json_output = binary()
        .arg("check")
        .arg(&path)
        .arg("--json")
        .output()
        .expect("spawn pdf2");
    assert_exit(&json_output, 0);
    assert_eq!(
        stdout(&json_output),
        format!(
            "{{\"file\":\"{}\",\"pages\":1,\"ok\":true,\"failures\":[],\"findings\":[]}}\n",
            path.display()
        )
    );
}
