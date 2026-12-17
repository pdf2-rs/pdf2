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
fn page_boxes_reports_effective_boxes() {
    let output = binary()
        .args([
            "page-boxes",
            fixture("cropbox.pdf").to_str().expect("utf-8"),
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
    assert!(text.contains("\"mediaBox\""), "{text}");
    assert!(text.contains("\"cropBox\""), "{text}");
    assert!(text.contains("\"trimBox\""), "{text}");
    assert!(text.contains("\"bleedBox\""), "{text}");
    assert!(text.contains("\"artBox\""), "{text}");
}
