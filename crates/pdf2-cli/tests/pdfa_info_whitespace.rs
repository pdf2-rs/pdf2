//! CLI text/JSON tests for PDF/A-1b §6.7.3 shared-tree property reads.
//! Fixtures combine alternate prefixes, entities, CDATA/comments, significant
//! whitespace and creator cardinality; nested/malformed XML has unit coverage.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIELDS: &[(&str, &str)] = &[
    ("Title", "dc:title"),
    ("Author", "dc:creator"),
    ("Subject", "dc:description"),
    ("Keywords", "pdf:Keywords"),
    ("Creator", "xmp:CreatorTool"),
    ("Producer", "pdf:Producer"),
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn check(path: &Path, json: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pdf2"));
    command.args([
        "check",
        path.to_str().expect("utf-8 path"),
        "--profile",
        "pdfa-1b",
    ]);
    if json {
        command.arg("--json");
    }
    command.output().expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_clean(name: &str) {
    let path = fixture(name);
    let text = check(&path, false);
    assert!(text.status.success(), "{}", stdout(&text));
    assert!(!stdout(&text).contains("pdfa-info-sync"));

    let json = check(&path, true);
    assert!(json.status.success(), "{}", stdout(&json));
    let json = stdout(&json);
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(!json.contains("pdfa-info-sync"), "{json}");
}

fn assert_damaged(name: &str) {
    let path = fixture(name);
    let text = check(&path, false);
    assert_eq!(text.status.code(), Some(1), "{}", stdout(&text));
    let text = stdout(&text);
    let findings: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("pdfa-info-sync (6.7.3)"))
        .collect();
    assert_eq!(findings.len(), FIELDS.len(), "{text}");
    for (info, xmp) in FIELDS {
        assert!(
            findings
                .iter()
                .any(|line| line.contains(&format!("/Info /{info}"))
                    && line.contains(&format!("XMP {xmp}"))),
            "missing /Info /{info} ↔ {xmp} in {text}"
        );
    }

    let json = check(&path, true);
    assert_eq!(json.status.code(), Some(1), "{}", stdout(&json));
    let json = stdout(&json);
    assert_eq!(
        json.matches("\"check\":\"pdfa-info-sync\",\"clause\":\"6.7.3\"")
            .count(),
        FIELDS.len(),
        "{json}"
    );
    for (info, xmp) in FIELDS {
        assert!(json.contains(&format!("/Info /{info}")), "{json}");
        assert!(json.contains(&format!("XMP {xmp}")), "{json}");
    }
}

#[test]
fn alternate_prefixes_entities_cdata_comments_and_whitespace_stay_raw_equal() {
    assert_clean("pdfa1b-clean-info-whitespace.pdf");
}

#[test]
fn trimming_only_the_info_side_is_a_mismatch() {
    assert_damaged("pdfa1b-damaged-info-only-trimmed.pdf");
}

#[test]
fn trimming_only_the_xmp_side_is_a_mismatch() {
    assert_damaged("pdfa1b-damaged-xmp-only-trimmed.pdf");
}

#[test]
fn multiple_creator_entries_are_a_cardinality_mismatch() {
    let path = fixture("pdfa1b-damaged-info-creator-cardinality.pdf");
    let text = check(&path, false);
    assert_eq!(text.status.code(), Some(1), "{}", stdout(&text));
    let text = stdout(&text);
    assert_eq!(text.matches("pdfa-info-sync (6.7.3)").count(), 1, "{text}");
    assert!(text.contains("/Info /Author"), "{text}");
    assert!(
        text.contains("exactly one XMP dc:creator entry; found 2"),
        "{text}"
    );

    let json = check(&path, true);
    assert_eq!(json.status.code(), Some(1), "{}", stdout(&json));
    let json = stdout(&json);
    assert_eq!(
        json.matches("\"check\":\"pdfa-info-sync\"").count(),
        1,
        "{json}"
    );
    assert!(
        json.contains("exactly one XMP dc:creator entry; found 2"),
        "{json}"
    );
}
