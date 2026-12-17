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
fn limits_prints_active_limits_and_repair_state() {
    let output = binary()
        .args(["limits", fixture("text.pdf").to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("decoded limit:"), "{text}");
    assert!(text.contains("object limit:"), "{text}");
    assert!(text.contains("page limit:"), "{text}");
    assert!(text.contains("repaired: no"), "{text}");

    let output = binary()
        .args([
            "limits",
            fixture("text.pdf").to_str().expect("path"),
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = String::from_utf8_lossy(&output.stdout);
    assert!(json.contains("\"limits\":{\"decoded\":"), "{json}");
    assert!(json.contains("\"repaired\":false"), "{json}");
}
