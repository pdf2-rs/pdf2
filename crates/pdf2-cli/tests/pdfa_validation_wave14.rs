//! Tests for wave-14 PDF/A clause groups: file syntax (xref formatting,
//! indirect-object spacing and stream EOL markers), inline image properties
//! and image device colour spaces. Each group has generated clean and damaged
//! fixtures checked through the text and JSON CLI output.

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
fn xref_keyword_is_followed_by_a_single_end_of_line_marker() {
    assert_clean(
        &fixture("pdfa2b-clean-file-syntax.pdf"),
        "pdfa-2b",
        "pdfa-xref-format",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-xref-space.pdf"),
        "pdfa-2b",
        &[
            "pdfa-xref-format (6.1.4)",
            "xref keyword at offset",
            "followed by whitespace before its end-of-line marker",
        ],
        "\"check\":\"pdfa-xref-format\",\"clause\":\"6.1.4\"",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-xref-double-eol.pdf"),
        "pdfa-2b",
        &[
            "pdfa-xref-format (6.1.4)",
            "separated by more than one end-of-line marker",
        ],
        "\"check\":\"pdfa-xref-format\",\"clause\":\"6.1.4\"",
    );
}

#[test]
fn indirect_object_spacing_and_end_of_line_markers_are_reported() {
    assert_clean(
        &fixture("pdfa2b-clean-file-syntax.pdf"),
        "pdfa-2b",
        "pdfa-indirect-object",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-indirect-object.pdf"),
        "pdfa-2b",
        &[
            "pdfa-indirect-object (6.1.9)",
            "object number 8 and generation number are not separated by a single white-space character",
            "generation number and obj keyword of object 9 are not separated by a single white-space character",
            "obj keyword of object 10 is not followed by an end-of-line marker",
            "endobj keyword of object 11 is not preceded by an end-of-line marker",
            "endobj keyword of object 12 is not followed by an end-of-line marker",
            "object number 13 at offset",
            "is not preceded by an end-of-line marker",
        ],
        "\"check\":\"pdfa-indirect-object\",\"clause\":\"6.1.9\"",
    );
}

#[test]
fn stream_keyword_and_endstream_obey_end_of_line_rules() {
    assert_clean(
        &fixture("pdfa2b-clean-file-syntax.pdf"),
        "pdfa-2b",
        "pdfa-stream-syntax",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-stream-syntax.pdf"),
        "pdfa-2b",
        &[
            "pdfa-stream-syntax (6.1.7.1)",
            "has a whitespace character before the end-of-line marker",
            "followed by a CARRIAGE RETURN (0Dh) alone",
            "endstream keyword at offset",
            "is not preceded by an end-of-line marker",
        ],
        "\"check\":\"pdfa-stream-syntax\",\"clause\":\"6.1.7.1\"",
    );
}

#[test]
fn inline_images_forbid_interpolation_and_custom_rendering_intents() {
    assert_clean(
        &fixture("pdfa2b-clean-inline-props.pdf"),
        "pdfa-2b",
        "pdfa-inline-image-props",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-inline-props.pdf"),
        "pdfa-2b",
        &[
            "pdfa-inline-image-props (6.2.8.1)",
            "page 0 inline image has /Interpolate true",
            "page 0 inline image has /Intent /Custom",
        ],
        "\"check\":\"pdfa-inline-image-props\",\"clause\":\"6.2.8.1\"",
    );
}

#[test]
fn image_device_colour_spaces_need_a_matching_output_intent() {
    assert_clean(
        &fixture("pdfa2b-clean-image-colour.pdf"),
        "pdfa-2b",
        "pdfa-image-colour",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-image-colour.pdf"),
        "pdfa-2b",
        &[
            "pdfa-image-colour (6.2.4.3)",
            "Image XObject `/Im0` uses DeviceCMYK",
            "inline image uses DeviceCMYK",
        ],
        "\"check\":\"pdfa-image-colour\",\"clause\":\"6.2.4.3\"",
    );
}
