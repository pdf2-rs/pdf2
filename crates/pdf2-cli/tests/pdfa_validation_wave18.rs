//! Tests for wave-18 PDF/A clause groups: Type 3 font dictionaries and glyph
//! procedures, embedded font-program format consistency, ExtGState
//! black-generation keys, annotation dictionaries and interactive form field
//! types. Each group has generated clean and damaged fixtures checked through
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
fn type3_fonts_require_dictionary_entries_and_path_only_glyph_procedures() {
    assert_clean(
        &fixture("pdfa2b-clean-type3-font.pdf"),
        "pdfa-2b",
        "pdfa-type3-font",
    );
    let text = assert_finding(
        &fixture("pdfa2b-damaged-type3-font.pdf"),
        "pdfa-2b",
        &[
            "pdfa-type3-font (6.2.11.5)",
            "Type 3 font `/F1` lacks required PDF/A-2 entries: /FontBBox, /FontMatrix",
            "glyph `.notdef` procedure uses `rg`; PDF/A-2 forbids colour and image operators in glyph procedures",
        ],
        "\"check\":\"pdfa-type3-font\",\"clause\":\"6.2.11.5\"",
    );
    assert_eq!(
        text.matches("pdfa-type3-font (6.2.11.5)").count(),
        2,
        "{text}"
    );
}

#[test]
fn embedded_font_programs_must_match_the_font_subtype() {
    assert_clean(
        &fixture("pdfa2b-clean-font-program.pdf"),
        "pdfa-2b",
        "pdfa-font-program",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-font-program.pdf"),
        "pdfa-2b",
        &[
            "pdfa-font-program (6.2.11.4.2)",
            "font `/F1` is a Type 1 font but its descriptor embeds /FontFile2",
            "font `/F2` is a TrueType font but its descriptor embeds /FontFile",
        ],
        "\"check\":\"pdfa-font-program\",\"clause\":\"6.2.11.4.2\"",
    );
}

#[test]
fn extgstate_black_generation_keys_are_reported() {
    assert_clean(
        &fixture("pdfa2b-clean-black-generation.pdf"),
        "pdfa-2b",
        "pdfa-black-generation",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-black-generation.pdf"),
        "pdfa-2b",
        &[
            "pdfa-black-generation (6.2.5)",
            "ExtGState `/GS` carries a /BG black-generation key",
            "ExtGState `/GS` carries a /BG2 black-generation key",
            "ExtGState `/GS` carries a /UCR black-generation key",
            "ExtGState `/GS` carries a /UCR2 black-generation key",
        ],
        "\"check\":\"pdfa-black-generation\",\"clause\":\"6.2.5\"",
    );
}

#[test]
fn annotations_require_a_subtype_name_and_four_number_rect() {
    assert_clean(
        &fixture("pdfa2b-clean-annotation-dict.pdf"),
        "pdfa-2b",
        "pdfa-annotation-dict",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-annotation-dict.pdf"),
        "pdfa-2b",
        &[
            "pdfa-annotation-dict (6.3.1)",
            "page 0 annotation 0: annotation has no /Rect array of four numbers",
            "page 0 annotation 1: annotation has no /Rect array of four numbers",
            "page 0 annotation 2: annotation has no /Subtype name",
        ],
        "\"check\":\"pdfa-annotation-dict\",\"clause\":\"6.3.1\"",
    );
}

#[test]
fn form_fields_need_a_valid_or_inherited_field_type() {
    assert_clean(
        &fixture("pdfa2b-clean-form-field.pdf"),
        "pdfa-2b",
        "pdfa-form-field",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-form-field.pdf"),
        "pdfa-2b",
        &[
            "pdfa-form-field (6.4.1)",
            "AcroForm field `no-type`: form field has no /FT field type directly or inherited from its /Parent",
            "AcroForm field `bogus`: form field /FT is /Bogus, not one of Btn, Tx, Ch or Sig",
        ],
        "\"check\":\"pdfa-form-field\",\"clause\":\"6.4.1\"",
    );
}
