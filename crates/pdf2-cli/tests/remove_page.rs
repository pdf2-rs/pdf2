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
        "pdf2-cli-remove-page-{}-{}.pdf",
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
fn remove_page_writes_an_incremental_copy_without_the_page() {
    let out = temp_out();
    let output = binary()
        .args([
            "remove-page",
            fixture("calibration.pdf").to_str().expect("utf-8"),
            "--page",
            "2",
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
    assert_eq!(document.page_count().expect("pages"), 10);
    assert_eq!(document.declared_page_count().expect("declared"), 10);
}

#[test]
fn remove_page_out_of_range_is_an_input_error() {
    let out = temp_out();
    let output = binary()
        .args([
            "remove-page",
            fixture("calibration.pdf").to_str().expect("utf-8"),
            "--page",
            "99",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.0.exists());
}
