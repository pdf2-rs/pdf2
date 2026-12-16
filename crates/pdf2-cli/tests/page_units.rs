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
fn page_units_reports_user_unit_and_media_box() {
    let cropbox = fixture("cropbox.pdf");
    let output = binary()
        .args(["page-units", cropbox.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("page 1: user unit 2"), "{text}");
    assert!(text.contains("media 300 x 200"), "{text}");

    let output = binary()
        .args(["page-units", cropbox.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"userUnit\":2"), "{json}");
    assert!(json.contains("\"mediaWidth\":300"), "{json}");
    assert!(json.contains("\"mediaHeight\":200"), "{json}");

    let plain = fixture("page-tree.pdf");
    let output = binary()
        .args(["page-units", plain.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert!(
        stdout(&output).contains("\"userUnit\":1"),
        "{}",
        stdout(&output)
    );
}
