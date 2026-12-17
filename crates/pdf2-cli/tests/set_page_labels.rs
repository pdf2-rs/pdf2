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

#[test]
fn set_page_labels_writes_a_decimal_range() {
    let mut out = std::env::temp_dir();
    out.push(format!(
        "pdf2-cli-labels-set-{}-{}.pdf",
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
    let out = Temp(out);
    let output = binary()
        .args([
            "set-page-labels",
            fixture("calibration.pdf").to_str().expect("utf-8"),
            "--start",
            "1",
            "--style",
            "D",
            "--prefix",
            "p",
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
    let labels = document.page_labels().expect("labels");
    assert_eq!(labels.len(), 11);
    assert_eq!(labels[0], "p1");
    assert_eq!(labels[10], "p11");
}
