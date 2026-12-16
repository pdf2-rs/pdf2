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
fn permissions_decodes_flags_and_reports_unencrypted() {
    let encrypted = fixture("encrypted-r6.pdf");
    let output = binary()
        .args([
            "permissions",
            encrypted.to_str().expect("path"),
            "--password",
            "user",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("print: yes"), "{text}");
    assert!(text.contains("high-quality print: yes"), "{text}");

    let output = binary()
        .args([
            "permissions",
            encrypted.to_str().expect("path"),
            "--password",
            "user",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"fillForms\":true"), "{json}");
    assert!(json.contains("\"highQualityPrint\":true"), "{json}");

    let plain = fixture("page-tree.pdf");
    let output = binary()
        .args(["permissions", plain.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert!(stdout(&output).contains("\"permissions\":null"));
}
