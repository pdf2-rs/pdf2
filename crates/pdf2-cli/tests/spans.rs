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
fn spans_prints_text_lines_with_bounds() {
    let output = binary()
        .args([
            "spans",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--page",
            "1",
            "--json",
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"spans\":["), "{text}");
    assert!(text.contains("\"bounds\":["), "{text}");
    assert!(text.contains("\"text\":\""), "{text}");
}
