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
fn stream_offset_reports_stream_payload_offset() {
    let file = fixture("text.pdf");
    let output = binary()
        .args(["stream-offset", file.to_str().expect("path"), "4", "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = String::from_utf8_lossy(&output.stdout);
    assert!(json.contains("\"object\":4"), "{json}");
    assert!(!json.contains("\"offset\":null"), "{json}");

    let output = binary()
        .args(["stream-offset", file.to_str().expect("path"), "1"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("offset: none"));
}
