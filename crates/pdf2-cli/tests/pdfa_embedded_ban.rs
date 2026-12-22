//! Tests for the PDF/A-1b embedded-file ban (§6.1.11) through catalog/page
//! `/AF` and annotation `/FS` file specifications, not only `/Names`.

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

#[test]
fn pdfa1b_af_filespec_with_ef_trips_the_embedded_file_ban() {
    let path = fixture("pdfa1b-damaged-embedded-af.pdf");
    let output = check(&path, "pdfa-1b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-embedded-files (6.1.11)"),
        "catalog /AF filespec with /EF trips §6.1.11: {text}"
    );
    assert!(text.contains("catalog /AF"), "{text}");
    let json = stdout(&check(&path, "pdfa-1b", true));
    assert!(
        json.contains("\"check\":\"pdfa-embedded-files\",\"clause\":\"6.1.11\""),
        "{json}"
    );

    // PDF/A-2 allows embedded files (with conforming metadata), so the
    // PDF/A-1 ban must not fire under that profile.
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(!pdfa2.contains("pdfa-embedded-files"), "{pdfa2}");
    assert!(!pdfa2.contains("pdfa-embedded-file"), "{pdfa2}");
}
