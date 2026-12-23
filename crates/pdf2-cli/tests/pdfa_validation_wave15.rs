//! Tests for wave-15 PDF/A clause groups: simple-font metrics,
//! `.notdef` glyph references, trailing data after the last `%%EOF`, and
//! PDF/A-4 ToUnicode CMap values. Each group has generated clean and damaged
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
fn simple_fonts_need_first_last_and_matching_widths() {
    assert_clean(
        &fixture("pdfa2b-clean-font-widths.pdf"),
        "pdfa-2b",
        "pdfa-font-widths",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-font-widths.pdf"),
        "pdfa-2b",
        &[
            "pdfa-font-widths (6.2.11.2)",
            "font `/F2` has no integer /FirstChar",
            "font `/F3` has no integer /LastChar",
            "font `/F4` has 1 /Widths entries but /LastChar - /FirstChar + 1 is 2",
        ],
        "\"check\":\"pdfa-font-widths\",\"clause\":\"6.2.11.2\"",
    );
    // The same damaged fonts report the PDF/A-1 clause number.
    let text = stdout(&check(
        &fixture("pdfa2b-damaged-font-widths.pdf"),
        "pdfa-1b",
        false,
    ));
    assert!(text.contains("pdfa-font-widths (6.3.2)"), "{text}");
    // PDF/A-4 uses its own font clause.
    let text = stdout(&check(
        &fixture("pdfa2b-damaged-font-widths.pdf"),
        "pdfa-4",
        false,
    ));
    assert!(text.contains("pdfa-font-widths (6.2.10.2)"), "{text}");
}

#[test]
fn text_showing_a_notdef_glyph_is_reported() {
    assert_clean(
        &fixture("pdfa2b-clean-notdef.pdf"),
        "pdfa-2b",
        "pdfa-notdef",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-notdef.pdf"),
        "pdfa-2b",
        &[
            "pdfa-notdef (6.2.11.8)",
            "page 0 shows character code 65 with font `/F1`, which maps it to the .notdef glyph",
        ],
        "\"check\":\"pdfa-notdef\",\"clause\":\"6.2.11.8\"",
    );
    let text = stdout(&check(
        &fixture("pdfa2b-damaged-notdef.pdf"),
        "pdfa-4",
        false,
    ));
    assert!(text.contains("pdfa-notdef (6.2.10.9)"), "{text}");
}

#[test]
fn data_after_the_last_eof_marker_is_reported() {
    assert_clean(
        &fixture("pdfa2b-clean-trailing-data.pdf"),
        "pdfa-2b",
        "pdfa-trailing-data",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-trailing-data.pdf"),
        "pdfa-2b",
        &[
            "pdfa-trailing-data (6.1.3)",
            "data follows the last %%EOF marker",
        ],
        "\"check\":\"pdfa-trailing-data\",\"clause\":\"6.1.3\"",
    );
    assert_finding(
        &fixture("pdfa2b-damaged-trailing-eol.pdf"),
        "pdfa-2b",
        &["pdfa-trailing-data (6.1.3)", "at most a single EOL marker"],
        "\"check\":\"pdfa-trailing-data\",\"clause\":\"6.1.3\"",
    );
    // PDF/A-4 reports trailing data under its own existing finding.
    let text = stdout(&check(
        &fixture("pdfa2b-damaged-trailing-data.pdf"),
        "pdfa-4",
        false,
    ));
    assert!(!text.contains("pdfa-trailing-data"), "{text}");
    assert!(text.contains("pdfa4-after-eof"), "{text}");
}

#[test]
fn pdfa4_tounicode_cmaps_forbid_zero_and_fe_four_values() {
    assert_clean(
        &fixture("pdfa4-clean-tounicode.pdf"),
        "pdfa-4",
        "pdfa-tounicode",
    );
    assert_finding(
        &fixture("pdfa4-damaged-tounicode.pdf"),
        "pdfa-4",
        &[
            "pdfa-tounicode (6.2.10.7)",
            "font `/F1` ToUnicode CMap maps a code to U+FEFF",
            "font `/F1` ToUnicode CMap maps a code to U+0000",
        ],
        "\"check\":\"pdfa-tounicode\",\"clause\":\"6.2.10.7\"",
    );
    // The clause is PDF/A-4 only: PDF/A-2b does not report it.
    let text = stdout(&check(
        &fixture("pdfa4-damaged-tounicode.pdf"),
        "pdfa-2b",
        false,
    ));
    assert!(!text.contains("pdfa-tounicode"), "{text}");
}
