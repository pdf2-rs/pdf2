//! Tests for wave-19 PDF/A clause groups: the embedded TrueType `cmap` table
//! requirement, its `cmap` subtable encoding records, and optional-content
//! group dictionary names and intents. Each group has generated clean and
//! damaged fixtures checked through the text and JSON CLI output.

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

fn assert_finding(path: &Path, profile: &str, needles: &[&str], json_needle: &str) -> String {
    let output = check(path, profile, false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in needles {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(path, profile, true));
    assert!(json.contains(json_needle), "{json}");
    text
}

#[test]
fn embedded_truetype_programs_need_a_cmap_table() {
    assert_clean(
        &fixture("pdfa2b-clean-truetype-cmap.pdf"),
        "pdfa-2b",
        "pdfa-truetype-cmap",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-truetype-cmap.pdf"),
        "pdfa-2b",
        &[
            "pdfa-truetype-cmap (6.2.11.4.2)",
            "font `/F1` embeds a TrueType program with no `cmap` table",
        ],
        "\"check\":\"pdfa-truetype-cmap\",\"clause\":\"6.2.11.4.2\"",
    );
}

#[test]
fn embedded_truetype_cmap_subtables_match_the_symbolic_flag() {
    assert_clean(
        &fixture("pdfa2b-clean-truetype-cmap-encoding.pdf"),
        "pdfa-2b",
        "pdfa-truetype-cmap-encoding",
    );
    let text = assert_finding(
        &fixture("pdfa2b-damaged-truetype-cmap-encoding.pdf"),
        "pdfa-2b",
        &[
            "pdfa-truetype-cmap-encoding (6.2.11.6)",
            "non-symbolic TrueType font `/F1` embeds a cmap table whose only entry is the Microsoft Symbol (3,0) subtable",
            "symbolic TrueType font `/F2` embeds a cmap table with 2 encodings and no Microsoft Symbol (3,0) subtable",
        ],
        "\"check\":\"pdfa-truetype-cmap-encoding\",\"clause\":\"6.2.11.6\"",
    );
    assert_eq!(
        text.matches("pdfa-truetype-cmap-encoding (6.2.11.6)")
            .count(),
        2,
        "{text}"
    );
}

#[test]
fn optional_content_groups_need_a_name_and_valid_intent() {
    assert_clean(
        &fixture("pdfa2b-clean-ocg-name.pdf"),
        "pdfa-2b",
        "pdfa-ocg-name",
    );
    let text = assert_finding(
        &fixture("pdfa2b-damaged-ocg-name.pdf"),
        "pdfa-2b",
        &[
            "pdfa-ocg-name (6.9)",
            "optional content group 8 lacks a non-empty /Name text string",
            "optional content group 9 has an invalid /Intent",
        ],
        "\"check\":\"pdfa-ocg-name\",\"clause\":\"6.9\"",
    );
    assert_eq!(text.matches("pdfa-ocg-name (6.9)").count(), 2, "{text}");
}
