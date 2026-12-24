//! Tests for wave-21 PDF 2.0 conformance checks: page-label number trees,
//! sibling form field names, choice-field options, stream filter entries and
//! annotation quadrant points. Each group has generated clean and damaged
//! fixtures checked through text and JSON.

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
fn page_label_keys_must_ascend_and_label_entries_are_typed() {
    assert_clean(
        &fixture("pdfa2b-clean-page-labels.pdf"),
        "pdfa-2b",
        "pdf2-page-labels",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-page-labels.pdf"),
        "pdfa-2b",
        &[
            "pdf2-page-labels (12.4.2)",
            "key 1 does not follow the preceding key 1",
            "/S /Q",
            "/St 0",
            "/P that is not a text string",
        ],
        "\"check\":\"pdf2-page-labels\",\"clause\":\"12.4.2\"",
    );
}

#[test]
fn sibling_form_fields_must_have_distinct_partial_names() {
    assert_clean(
        &fixture("pdfa2b-clean-form-field-name.pdf"),
        "pdfa-2b",
        "pdf2-form-field-name",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-form-field-name.pdf"),
        "pdfa-2b",
        &[
            "pdf2-form-field-name (12.7.3.2)",
            "share the partial field name `Alpha`",
        ],
        "\"check\":\"pdf2-form-field-name\",\"clause\":\"12.7.3.2\"",
    );
}

#[test]
fn choice_field_options_and_indices_must_be_well_formed() {
    assert_clean(
        &fixture("pdfa2b-clean-choice-options.pdf"),
        "pdfa-2b",
        "pdf2-choice-options",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-choice-options.pdf"),
        "pdfa-2b",
        &[
            "pdf2-choice-options (12.7.4.4)",
            "/Opt entry 1 is not a text string or a two-string export/display array",
            "/Opt entry 2 is not a text string or a two-string export/display array",
            "/I entry 5 is outside the /Opt range of 3 entries",
        ],
        "\"check\":\"pdf2-choice-options\",\"clause\":\"12.7.4.4\"",
    );
}

#[test]
fn stream_filters_and_decode_parms_must_have_matching_shape() {
    assert_clean(
        &fixture("pdfa2b-clean-stream-filter.pdf"),
        "pdfa-2b",
        "pdf2-stream-filter",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-stream-filter.pdf"),
        "pdfa-2b",
        &[
            "pdf2-stream-filter (7.3.8.2)",
            "stream object 8: /Filter is not a filter name or an array of names",
            "stream object 9: /DecodeParms has 1 entries but /Filter names 2 filters",
        ],
        "\"check\":\"pdf2-stream-filter\",\"clause\":\"7.3.8.2\"",
    );
}

#[test]
fn annotation_quad_points_need_eight_numbers_per_quadrilateral() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-quadpoints.pdf"),
        "pdfa-2b",
        "pdf2-annotation-quadpoints",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-quadpoints.pdf"),
        "pdfa-2b",
        &[
            "pdf2-annotation-quadpoints (12.5.6.5)",
            "page 0 annotation 0: /QuadPoints has 7 entries; it must be a non-zero multiple of 8",
            "page 0 annotation 1: /QuadPoints entry 7 is not a number",
        ],
        "\"check\":\"pdf2-annotation-quadpoints\",\"clause\":\"12.5.6.5\"",
    );
}

#[test]
fn wave21_checks_apply_to_pdfa4_too() {
    let text = assert_finding(
        &fixture("pdfa2b-damaged-annotation-quadpoints.pdf"),
        "pdfa-4",
        &["pdfa4-version"],
        "\"check\":\"pdf2-annotation-quadpoints\",\"clause\":\"12.5.6.5\"",
    );
    assert!(
        text.contains("pdf2-annotation-quadpoints (12.5.6.5)"),
        "{text}"
    );
}
