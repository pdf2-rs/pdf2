//! Tests for wave-23 PDF 2.0 navigation structure clause groups: outlines,
//! explicit destinations, action dictionaries, page transitions and name
//! trees. Each group has generated clean and damaged fixtures checked through
//! text and JSON CLI output.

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
fn outline_items_need_title_parent_and_integer_count() {
    assert_clean(
        &fixture("pdfa2b-clean-outline.pdf"),
        "pdfa-2b",
        "pdf2-outline",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-outline.pdf"),
        "pdfa-2b",
        &[
            "pdf2-outline (12.3.3)",
            "catalog /Outlines item 0 has no /Title",
            "catalog /Outlines item 1 has a /Title that is not a text string",
            "catalog /Outlines item 1 has a /Parent that does not resolve to a dictionary",
            "catalog /Outlines item 1 has a /Count that is not an integer",
        ],
        "\"check\":\"pdf2-outline\",\"clause\":\"12.3.3\"",
    );
}

#[test]
fn explicit_destinations_need_valid_page_fit_type_and_arguments() {
    assert_clean(
        &fixture("pdfa2b-clean-destination.pdf"),
        "pdfa-2b",
        "pdf2-destination",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-destination.pdf"),
        "pdfa-2b",
        &[
            "pdf2-destination (12.3.2.2)",
            "catalog /Dests entry `BadCount`: /FitH takes 1 argument(s) but the destination gives 0",
            "catalog /Dests entry `BadFit`: unknown destination fit type /Fitt",
            "catalog /Dests entry `BadFirst`: explicit destination first element is not a page reference or a non-negative page number",
            "catalog /Dests entry `BadArg`: /XYZ argument 2 is not a number or null",
        ],
        "\"check\":\"pdf2-destination\",\"clause\":\"12.3.2.2\"",
    );
}

#[test]
fn action_dictionaries_need_s_and_well_formed_next() {
    assert_clean(
        &fixture("pdfa2b-clean-action.pdf"),
        "pdfa-2b",
        "pdf2-action-dictionary",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-action.pdf"),
        "pdfa-2b",
        &[
            "pdf2-action-dictionary (12.6.2)",
            "catalog /OpenAction /Next entry 0: action dictionary has no /S",
            "catalog /OpenAction /Next entry 0 /Next is not an action dictionary",
            "catalog /OpenAction /Next entry 1: /S is not a name",
            "catalog /OpenAction /Next entry 2 is not an action dictionary",
        ],
        "\"check\":\"pdf2-action-dictionary\",\"clause\":\"12.6.2\"",
    );
}

#[test]
fn page_transitions_need_standard_style_duration_and_direction() {
    assert_clean(
        &fixture("pdfa2b-clean-page-transition.pdf"),
        "pdfa-2b",
        "pdf2-page-transition",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-page-transition.pdf"),
        "pdfa-2b",
        &[
            "pdf2-page-transition (12.4.4)",
            "page 0 /Trans: /S /Zoom is not a standard transition style",
            "page 0 /Trans: /D is -1, which is negative",
            "page 0 /Trans: /Dm is /Diagonal; it must be /H or /V",
        ],
        "\"check\":\"pdf2-page-transition\",\"clause\":\"12.4.4\"",
    );
}

#[test]
fn name_tree_nodes_need_ordered_keys_and_limits() {
    assert_clean(
        &fixture("pdfa2b-clean-name-tree.pdf"),
        "pdfa-2b",
        "pdf2-name-tree",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-name-tree.pdf"),
        "pdfa-2b",
        &[
            "pdf2-name-tree (7.9.6)",
            "key `B` does not follow the preceding key `C`",
            "/Names has 3 entries; it must hold key/value pairs",
            "/Names has a key that is not a text string",
            "has no /Limits",
        ],
        "\"check\":\"pdf2-name-tree\",\"clause\":\"7.9.6\"",
    );
}

#[test]
fn wave23_checks_apply_to_pdfa4_too() {
    let text = assert_finding(
        &fixture("pdfa2b-damaged-outline.pdf"),
        "pdfa-4",
        &["pdfa4-version"],
        "\"check\":\"pdf2-outline\",\"clause\":\"12.3.3\"",
    );
    assert!(text.contains("pdf2-outline (12.3.3)"), "{text}");
}
