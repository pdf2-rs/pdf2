//! Tests for wave-13 PDF/A clause groups: XMP identification-schema namespace
//! and prefix, hexadecimal string syntax, font-subset naming, CIDSystemInfo
//! Supplement and predefined CMap family, and Indexed colour-space bases. Each
//! group has generated clean and damaged fixtures checked through the text and
//! JSON CLI output.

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
fn identification_schema_requires_pdfaid_prefix_and_namespace() {
    assert_clean(
        &fixture("pdfa2b-clean-ident-schema.pdf"),
        "pdfa-2b",
        "pdfa-identification-schema",
    );
    let prefix = fixture("pdfa2b-damaged-ident-prefix.pdf");
    let output = check(&prefix, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-identification-schema (6.6.4)",
        "binds the PDF/A Identification namespace to prefix `pdfa` rather than `pdfaid`",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&prefix, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-identification-schema\",\"clause\":\"6.6.4\""),
        "{json}"
    );
    let namespace = fixture("pdfa2b-damaged-ident-namespace.pdf");
    let text = stdout(&check(&namespace, "pdfa-2b", false));
    assert_eq!(
        text.matches("pdfa-identification-schema (6.6.4)").count(),
        1,
        "{text}"
    );
    assert!(
        text.contains("binds prefix `pdfaid` to namespace"),
        "{text}"
    );
    assert!(text.contains("http://www.aiim.org/pdfa/"), "{text}");
}

#[test]
fn hex_strings_require_even_valid_hexadecimal_digits() {
    assert_clean(
        &fixture("pdfa2b-clean-hex-strings.pdf"),
        "pdfa-2b",
        "pdfa-hex-string",
    );
    let path = fixture("pdfa2b-damaged-hex-strings.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-hex-string (6.1.6)",
        "odd number of non-whitespace digits (3)",
        "contains byte 0x5A, which is outside 0-9, A-F or a-f",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-hex-string\",\"clause\":\"6.1.6\""),
        "{json}"
    );
}

#[test]
fn font_subset_names_need_six_letter_tags_and_matching_font_name() {
    assert_clean(
        &fixture("pdfa2b-clean-font-subset.pdf"),
        "pdfa-2b",
        "pdfa-font-subset",
    );
    let path = fixture("pdfa2b-damaged-font-subset.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-font-subset (6.2.11.4.2)",
        "/FontName /GHIJKL+OtherFont while /BaseFont is /ABCDEF+CleanFont",
        "/BaseFont /ABCDE+BadTag, whose subset tag is not six uppercase ASCII letters",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-font-subset\",\"clause\":\"6.2.11.4.2\""),
        "{json}"
    );
}

#[test]
fn cid_system_info_checks_supplement_and_predefined_cmap_family() {
    assert_clean(
        &fixture("pdfa2b-clean-cid-system-info.pdf"),
        "pdfa-2b",
        "pdfa-cid-system-info",
    );
    let path = fixture("pdfa2b-damaged-cid-system-info.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-cid-system-info (6.2.11.3.2)",
        "CIDFont /CIDSystemInfo Supplement 0 is less than its embedded CMap's Supplement 2",
        "pdfa-cid-system-info (6.2.11.3.1)",
        "uses predefined CMap /90ms-RKSJ-H (Adobe-Japan1)",
        "is (Adobe/Identity)",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-cid-system-info\",\"clause\":\"6.2.11.3.2\""),
        "{json}"
    );
}

#[test]
fn indexed_base_rejects_nested_indices_patterns_and_uncalibrated_device_spaces() {
    assert_clean(
        &fixture("pdfa2b-clean-indexed-base.pdf"),
        "pdfa-2b",
        "pdfa-indexed-base",
    );
    let path = fixture("pdfa2b-damaged-indexed-base.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-indexed-base (6.2.4.5)",
        "resource colour space `/CS1` is an Indexed colour space whose base is another Indexed colour space",
        "resource colour space `/CS2` is an Indexed colour space with a DeviceCMYK base",
        "resource colour space `/CS3` is an Indexed colour space whose base is a Pattern colour space",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-indexed-base\",\"clause\":\"6.2.4.5\""),
        "{json}"
    );
}
