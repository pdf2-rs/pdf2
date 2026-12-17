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
fn xref_summary_prints_counts() {
    let file = fixture("text.pdf");
    let output = binary()
        .args(["xref-summary", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("entries:"), "{text}");
    assert!(text.contains("in-use:"), "{text}");

    let output = binary()
        .args(["xref-summary", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = String::from_utf8_lossy(&output.stdout);
    assert!(json.contains("\"xref\":{\"total\":"), "{json}");
    assert!(json.contains("\"compressed\":"), "{json}");
}
