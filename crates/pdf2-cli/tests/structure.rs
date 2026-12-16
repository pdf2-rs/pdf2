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
fn structure_reports_tagged_tree_and_untagged_state() {
    let tagged = fixture("tagged.pdf");
    let output = binary()
        .args(["structure", tagged.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("tagged: yes"), "{text}");
    assert!(text.contains("Document"), "{text}");
    assert!(text.contains("Span"), "{text}");
    assert!(text.contains("actual: replaced text"), "{text}");

    let output = binary()
        .args(["structure", tagged.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"tagged\":true"), "{json}");
    assert!(json.contains("\"kind\":\"Document\""), "{json}");
    assert!(json.contains("\"content\":0"), "{json}");

    let plain = fixture("page-tree.pdf");
    let output = binary()
        .args(["structure", plain.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"tagged\":false"), "{json}");
    assert!(json.contains("\"structure\":null"), "{json}");
}
