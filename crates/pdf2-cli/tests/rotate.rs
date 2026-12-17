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

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp_out() -> Temp {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-rotate-{}-{}.pdf",
        std::process::id(),
        format_args!(
            "{}-{}",
            std::thread::current().name().unwrap_or(""),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        )
    ));
    Temp(path)
}

#[test]
fn rotate_writes_an_incremental_copy_with_the_new_rotation() {
    let out = temp_out();
    let output = binary()
        .args([
            "rotate",
            fixture("calibration.pdf").to_str().expect("utf-8"),
            "--page",
            "2",
            "--degrees",
            "90",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert_eq!(document.page(0).expect("page 1").rotate, 0);
    assert_eq!(document.page(1).expect("page 2").rotate, 90);
}

#[test]
fn rotate_rejects_a_non_multiple_of_90_as_a_usage_error() {
    let out = temp_out();
    let output = binary()
        .args([
            "rotate",
            fixture("calibration.pdf").to_str().expect("utf-8"),
            "--page",
            "1",
            "--degrees",
            "45",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("multiple of 90"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
