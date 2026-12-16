use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn page_content_prints_decoded_streams() {
    let text = fixture("text.pdf");
    let path = text.to_str().expect("path");
    let output = binary()
        .args(["page-content", path])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let content = stdout(&output);
    assert!(content.contains("Hello, PDF 2.0"), "{content}");
    assert!(content.contains("Tj"), "{content}");

    let output = binary()
        .args(["page-content", path, "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"page\":1"), "{json}");
    assert!(json.contains("\"content\":\""), "{json}");
}
