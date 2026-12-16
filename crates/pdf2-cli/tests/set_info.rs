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
        "pdf2-cli-set-info-{}-{}.pdf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    Temp(path)
}

#[test]
fn set_info_writes_title_author_and_date() {
    let out = temp_out();
    let output = binary()
        .args([
            "set-info",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--title",
            "Edited title",
            "--author",
            "A. Author",
            "--mod-date",
            "D:20261217000000Z",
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
    let info = document.info_fields().expect("info").expect("present");
    assert_eq!(info.title.as_deref(), Some("Edited title"));
    assert_eq!(info.author.as_deref(), Some("A. Author"));
    assert_eq!(info.modification_date.as_deref(), Some("D:20261217000000Z"));
}

#[test]
fn set_info_refuses_an_invalid_date_without_writing() {
    let out = temp_out();
    let output = binary()
        .args([
            "set-info",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--creation-date",
            "not a date",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.0.exists());
}
