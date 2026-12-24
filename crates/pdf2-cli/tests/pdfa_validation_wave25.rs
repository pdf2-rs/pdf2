//! Tests for wave-25 PDF 2.0 display and annotation presentation clause groups:
//! annotation borders, annotation colours, page tab order, catalog page
//! layout/mode and viewer preferences. Each group has generated clean and
//! damaged fixtures checked through text and JSON CLI output.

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
fn annotation_borders_need_valid_shape_ranges_and_styles() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-border.pdf"),
        "pdfa-2b",
        "pdf2-annotation-border",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-border.pdf"),
        "pdfa-2b",
        &[
            "pdf2-annotation-border (12.5.4)",
            "page 0 annotation 0: /Border entry 2 is -2; it must be non-negative",
            "page 0 annotation 1: /Border has 2 entries; it must hold three numbers and an optional dash array",
            "page 0 annotation 2: /Border is not an array",
            "page 0 annotation 3: /Border dash pattern entry 1 is -1; it must be non-negative",
            "page 0 annotation 4: /BS is not a dictionary",
            "page 0 annotation 5: /BS /W is -1; it must be non-negative",
            "page 0 annotation 5: /BS /S is /Z; it must be one of /S, /D, /B, /I or /U",
            "page 0 annotation 5: /BS /D entry 1 is not a number",
        ],
        "\"check\":\"pdf2-annotation-border\",\"clause\":\"12.5.4\"",
    );
}

#[test]
fn annotation_colours_need_up_to_four_components_in_range() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-colour.pdf"),
        "pdfa-2b",
        "pdf2-annotation-colour",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-colour.pdf"),
        "pdfa-2b",
        &[
            "pdf2-annotation-colour (12.5.3)",
            "page 0 annotation 0: /C is not an array",
            "page 0 annotation 1: /C entry 0 is 1.5, outside the 0.0 to 1.0 range",
            "page 0 annotation 2: /C has 5 entries; it must hold at most four numbers",
            "page 0 annotation 3: /C entry 1 is not a number",
        ],
        "\"check\":\"pdf2-annotation-colour\",\"clause\":\"12.5.3\"",
    );
}

#[test]
fn page_tab_orders_must_be_standard_names() {
    assert_clean(
        &fixture("pdfa2b-clean-page-tabs.pdf"),
        "pdfa-2b",
        "pdf2-page-tabs",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-page-tabs.pdf"),
        "pdfa-2b",
        &[
            "pdf2-page-tabs (7.7.3.3)",
            "page 0 /Tabs is /X; it must be one of /R, /C, /S, /A or /W",
            "page 1 /Tabs is not a name",
        ],
        "\"check\":\"pdf2-page-tabs\",\"clause\":\"7.7.3.3\"",
    );
}

#[test]
fn catalog_page_layout_and_mode_must_be_standard_names() {
    assert_clean(
        &fixture("pdfa2b-clean-catalog-display.pdf"),
        "pdfa-2b",
        "pdf2-catalog-display",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-catalog-display.pdf"),
        "pdfa-2b",
        &[
            "pdf2-catalog-display (7.7.2)",
            "catalog /PageLayout is /Grid, which is not a standard page layout",
            "catalog /PageMode is not a name",
        ],
        "\"check\":\"pdf2-catalog-display\",\"clause\":\"7.7.2\"",
    );
}

#[test]
fn viewer_preferences_need_permitted_values_and_well_formed_arrays() {
    assert_clean(
        &fixture("pdfa2b-clean-viewer-preferences.pdf"),
        "pdfa-2b",
        "pdf2-viewer-preferences",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-viewer-preferences.pdf"),
        "pdfa-2b",
        &[
            "pdf2-viewer-preferences (12.2)",
            "/ViewerPreferences /Direction is /UpsideDown; it is not a standard value",
            "/ViewerPreferences /PrintScaling is /Grow; it is not a standard value",
            "/ViewerPreferences /Duplex is /Both; it is not a standard value",
            "/ViewerPreferences /NonFullScreenPageMode is /Thumbs; it is not a standard value",
            "/ViewerPreferences /ViewArea is /Trim; it is not a standard value",
            "/ViewerPreferences /FitWindow is not a boolean",
            "/ViewerPreferences /NumCopies is 0; it must be at least 1",
            "/ViewerPreferences /PrintPageRange pair 1 starts at 1, which does not follow the preceding range ending at 2",
            "/ViewerPreferences /Enforce entry 1 is /Bogus, which is not an enforceable preference",
            "/ViewerPreferences /Enforce repeats /HideToolbar",
        ],
        "\"check\":\"pdf2-viewer-preferences\",\"clause\":\"12.2\"",
    );
}

#[test]
fn wave25_checks_apply_to_pdfa4_too() {
    let text = assert_finding(
        &fixture("pdfa2b-damaged-catalog-display.pdf"),
        "pdfa-4",
        &[
            "pdfa4-version",
            "catalog /PageLayout is /Grid, which is not a standard page layout",
        ],
        "\"check\":\"pdf2-catalog-display\",\"clause\":\"7.7.2\"",
    );
    assert!(text.contains("pdf2-catalog-display (7.7.2)"), "{text}");
}
