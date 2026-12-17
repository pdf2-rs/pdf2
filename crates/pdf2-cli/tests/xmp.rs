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
fn xmp_prints_the_raw_metadata_packet() {
    let output = binary()
        .args([
            "xmp",
            fixture("encrypted-r6.pdf").to_str().expect("utf-8"),
            "--password",
            "user",
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("<"), "{text}");
    assert!(text.contains("xmp"), "{text}");
}
