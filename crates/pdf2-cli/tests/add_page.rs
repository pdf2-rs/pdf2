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
        "pdf2-cli-add-page-{}-{}.pdf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    Temp(path)
}

#[test]
fn add_page_appends_a_page_with_the_document_box() {
    let out = temp_out();
    let output = binary()
        .args([
            "add-page",
            fixture("calibration.pdf").to_str().expect("utf-8"),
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
    assert_eq!(document.page_count().expect("pages"), 12);
    let first = document.page(0).expect("page 1");
    let added = document.page(11).expect("added page");
    assert_eq!(added.media_box, first.media_box);
}
