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
fn contains_object_reports_presence_and_absence() {
    let file = fixture("text.pdf");
    let output = binary()
        .args(["contains-object", file.to_str().expect("path"), "1"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("yes"));

    let output = binary()
        .args([
            "contains-object",
            file.to_str().expect("path"),
            "999",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = String::from_utf8_lossy(&output.stdout);
    assert!(json.contains("\"object\":999"), "{json}");
    assert!(json.contains("\"exists\":false"), "{json}");
}
