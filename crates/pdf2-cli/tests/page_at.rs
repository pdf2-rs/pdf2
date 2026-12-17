use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

#[test]
fn page_at_lists_pages_containing_a_point() {
    let file = fixture("text.pdf");
    let output = binary()
        .args([
            "page-at",
            file.to_str().expect("path"),
            "10",
            "10",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"pages\":[1]"));

    let output = binary()
        .args([
            "page-at",
            file.to_str().expect("path"),
            "1000",
            "1000",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"pages\":[]"));
}
