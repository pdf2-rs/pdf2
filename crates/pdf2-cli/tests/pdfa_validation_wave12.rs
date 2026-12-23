//! Tests for wave-12 PDF/A clause groups: permissions dictionaries, signature
//! `/ByteRange` coverage, JPEG2000 image headers and ICCBased CMYK overprint
//! mode. Each group has generated clean and damaged fixtures checked through
//! the text and JSON CLI output.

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
fn permissions_report_forbidden_keys_and_docmdp_reference_digests() {
    assert_clean(&fixture("pdfa2b-clean-perms.pdf"), "pdfa-2b", "pdfa-perms");
    let path = fixture("pdfa2b-damaged-perms.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-perms (6.1.12)",
        "/Bogus",
        "/DocMDP signature reference dictionary",
        "DigestMethod",
        "DigestValue",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-perms\",\"clause\":\"6.1.12\""),
        "{json}"
    );
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(!pdfa4.contains("pdfa-perms"), "{pdfa4}");
}

#[test]
fn signature_byterange_must_cover_the_whole_file() {
    assert_clean(
        &fixture("pdfa2b-clean-signature.pdf"),
        "pdfa-2b",
        "pdfa-signature",
    );
    let path = fixture("pdfa2b-damaged-signature.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-signature (6.4.3)",
        "does not cover the entire file",
        "/ByteRange",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-signature\",\"clause\":\"6.4.3\""),
        "{json}"
    );
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(!pdfa4.contains("pdfa-signature"), "{pdfa4}");
}

#[test]
fn jpeg2000_headers_check_channels_depth_colour_methods_and_ciejab() {
    assert_clean(
        &fixture("pdfa2b-clean-jpeg2000.pdf"),
        "pdfa-2b",
        "pdfa-jpeg2000",
    );
    let path = fixture("pdfa2b-damaged-jpeg2000.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-jpeg2000 (6.2.8.3)",
        "5 colour channels",
        "colour space specifications and 2 with APPROX 1",
        "METH 0x00",
        "enumerated colour space 19 (CIEJab)",
        "bit depth outside 1 to 38",
        "differing bit depths",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-jpeg2000\",\"clause\":\"6.2.8.3\""),
        "{json}"
    );
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-jpeg2000 (6.2.7.3)"), "{pdfa4}");
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-jpeg2000"), "{pdfa1}");
}

#[test]
fn overprint_mode_one_with_iccbased_cmyk_is_reported_for_fill_and_stroke() {
    assert_clean(
        &fixture("pdfa2b-clean-overprint.pdf"),
        "pdfa-2b",
        "pdfa-overprint",
    );
    let path = fixture("pdfa2b-damaged-overprint.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-overprint (6.2.4.2)",
        "ICCBased CMYK fill colour while fill overprinting is enabled",
        "ICCBased CMYK stroke colour while stroke overprinting is enabled",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-overprint\",\"clause\":\"6.2.4.2\""),
        "{json}"
    );
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-overprint (6.2.4.2)"), "{pdfa4}");
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-overprint"), "{pdfa1}");
}
