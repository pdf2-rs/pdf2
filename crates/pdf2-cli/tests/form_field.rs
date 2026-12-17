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
fn form_field_reports_one_field_and_null_for_unknown() {
    let output = binary()
        .args([
            "form-field",
            fixture("forms-fill.pdf").to_str().expect("utf-8"),
            "Bare",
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
    assert!(text.contains("\"name\":\"Bare\""), "{text}");
    assert!(text.contains("\"kind\":\"Tx\""), "{text}");

    let missing = binary()
        .args([
            "form-field",
            fixture("forms-fill.pdf").to_str().expect("utf-8"),
            "Missing",
            "--json",
        ])
        .output()
        .expect("spawn pdf2");
    assert!(String::from_utf8_lossy(&missing.stdout).contains("\"field\":null"));
}
