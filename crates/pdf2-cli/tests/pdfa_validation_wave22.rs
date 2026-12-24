//! Tests for wave-22 PDF/A and PDF 2.0 clause groups: signature `/SubFilter`,
//! appearance-stream `/BBox`, annotation `/CA` opacity, popup links and reply
//! relations. Each group has generated clean and damaged fixtures checked
//! through text and JSON CLI output.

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
fn signature_subfilter_must_be_detached_pkcs7_or_cades() {
    assert_clean(
        &fixture("pdfa2b-clean-signature-subfilter.pdf"),
        "pdfa-2b",
        "pdfa-signature-subfilter",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-signature-subfilter.pdf"),
        "pdfa-2b",
        &[
            "pdfa-signature-subfilter (6.4.3)",
            "/SubFilter is /adbe.pkcs7.sha1",
            "/adbe.pkcs7.detached or /ETSI.CAdES.detached",
        ],
        "\"check\":\"pdfa-signature-subfilter\",\"clause\":\"6.4.3\"",
    );
}

#[test]
fn normal_appearance_streams_need_a_bbox() {
    assert_clean(
        &fixture("pdfa2b-clean-appearance-bbox.pdf"),
        "pdfa-2b",
        "pdfa-appearance-bbox",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-appearance-bbox.pdf"),
        "pdfa-2b",
        &[
            "pdfa-appearance-bbox (6.3.3)",
            "normal appearance stream has no /BBox array of four numbers",
        ],
        "\"check\":\"pdfa-appearance-bbox\",\"clause\":\"6.3.3\"",
    );
}

#[test]
fn annotation_opacity_must_be_between_zero_and_one() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-opacity.pdf"),
        "pdfa-2b",
        "pdf2-annotation-opacity",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-opacity.pdf"),
        "pdfa-2b",
        &[
            "pdf2-annotation-opacity (12.5.3)",
            "/CA is 1.5, outside the 0.0 to 1.0 range",
        ],
        "\"check\":\"pdf2-annotation-opacity\",\"clause\":\"12.5.3\"",
    );
}

#[test]
fn popup_links_must_name_a_popup_annotation() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-popup.pdf"),
        "pdfa-2b",
        "pdf2-annotation-popup",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-popup.pdf"),
        "pdfa-2b",
        &[
            "pdf2-annotation-popup (12.5.3)",
            "/Popup does not reference a Popup annotation",
        ],
        "\"check\":\"pdf2-annotation-popup\",\"clause\":\"12.5.3\"",
    );
}

#[test]
fn reply_relations_allow_only_r_or_g() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-reply.pdf"),
        "pdfa-2b",
        "pdf2-annotation-reply",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-reply.pdf"),
        "pdfa-2b",
        &[
            "pdf2-annotation-reply (12.5.3)",
            "/RT is /X",
            "PDF 2.0 allows only /R or /G",
        ],
        "\"check\":\"pdf2-annotation-reply\",\"clause\":\"12.5.3\"",
    );
}
