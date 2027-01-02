//! Tests for the wave-26 PDF 2.0 base clauses: annotation flag bits (ISO
//! 32000-2 §12.5.3, Table 167) and interactive-form field `/Ff` bits
//! (§12.7.3, Tables 227, 229, 231 and 233). Each case has a generated clean
//! control and a damaged fixture checked through text and JSON CLI output
//! under the standalone `pdf2` profile and every PDF/A profile.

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
fn annotation_flags_need_defined_bits_only() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-flags.pdf"),
        "pdfa-2b",
        "pdf2-annotation-flags",
    );
    assert_clean(
        &fixture("pdfa2b-clean-annotation-flags.pdf"),
        "pdf2",
        "pdf2-annotation-flags",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-flags.pdf"),
        "pdfa-2b",
        &[
            "pdf2-annotation-flags (12.5.3)",
            "page 0 annotation 0: /F=8196 sets reserved bit(s) 14",
            "page 0 annotation 1: /F=1028 sets reserved bit(s) 11",
            "page 0 annotation 2: /F=2097156 sets reserved bit(s) 22",
            "page 0 annotation 3: /F=4194308 sets reserved bit(s) 23",
        ],
        "\"check\":\"pdf2-annotation-flags\",\"clause\":\"12.5.3\"",
    );
}

#[test]
fn form_field_flags_must_stay_within_the_field_type() {
    assert_clean(
        &fixture("pdfa2b-clean-form-field-flags.pdf"),
        "pdfa-2b",
        "pdf2-form-field-flags",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-form-field-flags.pdf"),
        "pdfa-2b",
        &[
            "pdf2-form-field-flags (12.7.3)",
            "the AcroForm /Fields array entry 0: /Ff=4096 sets reserved bit 13, which field type /Btn does not define",
            "the AcroForm /Fields array entry 1: /Ff=32768 sets reserved bit 16, which field type /Tx does not define",
            "the AcroForm /Fields array entry 2: /Ff=8192 sets reserved bit 14, which field type /Ch does not define",
            "the AcroForm /Fields array entry 3: /Ff=4096 sets reserved bit 13, which field type /Sig does not define",
            "the AcroForm /Fields array entry 4: /Ff is not an integer",
            "the AcroForm /Fields array entry 5: /Ff=-1 is outside the unsigned 32-bit field flag range",
            "the AcroForm /Fields array entry 6 /Kids entry 0: /Ff=32768 sets reserved bit 16, which field type /Tx does not define",
            "page 0 annotation 0: /Ff=32768 sets reserved bit 16, which field type /Tx does not define",
        ],
        "\"check\":\"pdf2-form-field-flags\",\"clause\":\"12.7.3\"",
    );
}

#[test]
fn wave26_checks_apply_to_every_profile() {
    for profile in ["pdf2", "pdfa-1b", "pdfa-2b", "pdfa-3b", "pdfa-4"] {
        let text = assert_finding(
            &fixture("pdfa2b-damaged-annotation-flags.pdf"),
            profile,
            &["pdf2-annotation-flags (12.5.3)", "page 0 annotation 0"],
            "\"check\":\"pdf2-annotation-flags\",\"clause\":\"12.5.3\"",
        );
        assert!(
            text.contains("sets reserved bit(s) 14"),
            "{profile}: {text}"
        );
    }
    let damaged = fixture("pdfa2b-damaged-form-field-flags.pdf");
    for profile in ["pdfa-1b", "pdfa-2b", "pdfa-3b", "pdfa-4", "pdf2"] {
        let text = assert_finding(
            &damaged,
            profile,
            &["pdf2-form-field-flags (12.7.3)", "sets reserved bit"],
            "\"check\":\"pdf2-form-field-flags\",\"clause\":\"12.7.3\"",
        );
        assert!(text.contains("page 0 annotation 0"), "{text}");
    }
    let text = assert_finding(
        &damaged,
        "pdfa-4",
        &["pdfa4-version", "pdf2-form-field-flags (12.7.3)"],
        "\"check\":\"pdf2-form-field-flags\",\"clause\":\"12.7.3\"",
    );
    assert!(
        text.contains("PDF/A-4 requires a %PDF-2.n header"),
        "{text}"
    );
}
