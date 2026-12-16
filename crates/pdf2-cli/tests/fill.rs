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
        "pdf2-cli-fill-{}-{}.pdf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    Temp(path)
}

#[test]
fn fill_sets_a_text_field_and_round_trips() {
    let out = temp_out();
    let output = binary()
        .args([
            "fill",
            fixture("forms-fill.pdf").to_str().expect("utf-8"),
            "Bare",
            "hello",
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
    let field = pdf2::field(&document, "Bare")
        .expect("field read")
        .expect("field present");
    assert_eq!(field.value, Some(pdf2::FieldValue::Text("hello".into())));
}

#[test]
fn fill_refuses_an_unknown_field_without_writing() {
    let out = temp_out();
    let output = binary()
        .args([
            "fill",
            fixture("forms-fill.pdf").to_str().expect("utf-8"),
            "Missing",
            "hello",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.0.exists());
}
