//! Tests for the PDF/A-1b `/Info`–XMP synchronization clause (§6.7.3),
//! including Keywords ↔ `pdf:Keywords` and Creator ↔ `xmp:CreatorTool`.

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
fn pdfa1b_keywords_and_creator_mismatch_trips_the_info_sync_clause() {
    let path = fixture("pdfa1b-damaged-info-sync.pdf");
    let output = check(&path, "pdfa-1b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-info-sync (6.7.3)"), "{text}");
    assert!(
        text.contains("/Keywords") && text.contains("pdf:Keywords"),
        "{text}"
    );
    assert!(
        text.contains("/Creator") && text.contains("xmp:CreatorTool"),
        "{text}"
    );
    let json = stdout(&check(&path, "pdfa-1b", true));
    assert!(
        json.contains("\"check\":\"pdfa-info-sync\",\"clause\":\"6.7.3\""),
        "{json}"
    );

    // PDF/A-2 and later do not carry the /Info–XMP synchronization clause.
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(!pdfa2.contains("pdfa-info-sync"), "{pdfa2}");
}
