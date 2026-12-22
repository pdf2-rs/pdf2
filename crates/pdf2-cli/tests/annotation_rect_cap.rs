//! CLI annotation/link rect parsing refuses finite endpoints with infinite extent.

use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

#[test]
fn add_link_refuses_an_overflowing_rect_before_writing() {
    let mut fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fixture.push("../../tests/fixtures/text.pdf");
    let mut out = std::env::temp_dir();
    out.push(format!("pdf2-rect-overflow-{}.pdf", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let output = binary()
        .args([
            "add-link",
            fixture.to_str().expect("utf-8"),
            "--page",
            "1",
            "--rect",
            "-1e308",
            "0",
            "1e308",
            "100",
            "--named-dest",
            "destination",
            "--out",
            out.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(1));
    assert!(!out.exists(), "refusal wrote no output file");
}
