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

fn temp_path(suffix: &str) -> Temp {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-attach-{}-{}-{suffix}",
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
fn attach_refuses_a_missing_payload_without_writing() {
    let out = temp_path("pdf");
    let output = binary()
        .args([
            "attach",
            fixture("text.pdf").to_str().expect("utf-8"),
            "missing.bin",
            temp_path("absent").0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.0.exists());
    assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
}

#[test]
fn attach_embeds_a_file_and_round_trips_its_bytes() {
    let payload = temp_path("bin");
    std::fs::write(&payload.0, b"attachment bytes").expect("write payload");
    let out = temp_path("pdf");
    let output = binary()
        .args([
            "attach",
            fixture("text.pdf").to_str().expect("utf-8"),
            "note.bin",
            payload.0.to_str().expect("utf-8"),
            "--description",
            "A note",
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
    let files = document.embedded_files().expect("embedded files");
    let file = files
        .iter()
        .find(|file| file.name == "note.bin")
        .expect("attached file present");
    assert_eq!(file.description.as_deref(), Some("A note"));
    assert_eq!(
        document.embedded_file_data(file).expect("data"),
        b"attachment bytes"
    );
}
