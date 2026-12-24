//! Tests for wave-20 PDF/A clause groups: output-intent ICC device class,
//! page transparency blending colour space, PDF/A-4 permissions `/UR3`
//! prohibition and output-intent cardinality, and annotation `/BM` blend
//! modes. Each group has generated clean and damaged fixtures checked through
//! text and JSON.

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
fn output_intent_profiles_must_be_output_or_monitor_profiles() {
    assert_clean(
        &fixture("pdfa2b-clean-output-intent-class.pdf"),
        "pdfa-2b",
        "pdfa-output-intent-class",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-output-intent-class.pdf"),
        "pdfa-2b",
        &[
            "pdfa-output-intent-class (6.2.3)",
            "device class `scnr`",
            "output (`prtr`) or monitor (`mntr`)",
        ],
        "\"check\":\"pdfa-output-intent-class\",\"clause\":\"6.2.3\"",
    );
}

#[test]
fn pages_with_transparency_need_a_blending_group_without_an_output_intent() {
    assert_clean(
        &fixture("pdfa2b-clean-page-transparency.pdf"),
        "pdfa-2b",
        "pdfa-page-transparency",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-page-transparency.pdf"),
        "pdfa-2b",
        &[
            "pdfa-page-transparency (6.2.10)",
            "page 0 uses transparency",
            "no /Group /CS blending colour space",
        ],
        "\"check\":\"pdfa-page-transparency\",\"clause\":\"6.2.10\"",
    );
}

#[test]
fn pdfa4_permissions_allow_only_docmdp() {
    assert_clean(
        &fixture("pdfa4-clean-perms.pdf"),
        "pdfa-4",
        "pdfa4-perms-docmdp",
    );
    assert_finding(
        &fixture("pdfa4-damaged-perms.pdf"),
        "pdfa-4",
        &[
            "pdfa4-perms-docmdp (6.1.11)",
            "carries /UR3",
            "only /DocMDP is permitted",
        ],
        "\"check\":\"pdfa4-perms-docmdp\",\"clause\":\"6.1.11\"",
    );
}

#[test]
fn pdfa4_allows_at_most_one_pdfa_output_intent() {
    assert_clean(
        &fixture("pdfa4-clean-output-intent-count.pdf"),
        "pdfa-4",
        "pdfa4-output-intent-count",
    );
    assert_finding(
        &fixture("pdfa4-damaged-output-intent-count.pdf"),
        "pdfa-4",
        &[
            "pdfa4-output-intent-count (6.2.3)",
            "contains 2 PDF/A output intents",
            "allows at most one",
        ],
        "\"check\":\"pdfa4-output-intent-count\",\"clause\":\"6.2.3\"",
    );
}

#[test]
fn annotation_blend_modes_must_be_defined_in_iso_32000() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-blend.pdf"),
        "pdfa-2b",
        "pdfa-annotation-blend",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-blend.pdf"),
        "pdfa-2b",
        &[
            "pdfa-annotation-blend (6.2.10)",
            "page 0 annotation 0: /BM",
            "blend mode defined in ISO 32000",
        ],
        "\"check\":\"pdfa-annotation-blend\",\"clause\":\"6.2.10\"",
    );
}
