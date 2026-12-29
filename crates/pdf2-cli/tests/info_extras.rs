//! CLI parity for `/Info` `/Trapped` and custom string entries (§14.3.3).

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp_file(name: &str, bytes: &[u8]) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-info-extras-{}-{}-{name}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, bytes).expect("write fixture");
    Temp(path)
}

fn path(file: &Temp) -> &str {
    file.0.to_str().expect("utf-8 path")
}

fn pdf_with_info(info: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        info.to_owned(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_success(output: &Output) -> String {
    let text = stdout(output);
    assert!(
        output.status.success(),
        "exit {:?}, stdout: {text}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

#[test]
fn info_reports_trapped_and_custom_entries_in_text_and_json() {
    let file = temp_file(
        "info.pdf",
        &pdf_with_info("<< /Title (Hello) /Trapped /True /Custom (value) >>"),
    );
    let text = assert_success(&run(&["info", path(&file)]));
    assert!(text.contains("info title: Hello"), "{text}");
    assert!(text.contains("info trapped: True"), "{text}");
    assert!(text.contains("info custom Custom: value"), "{text}");

    let json = assert_success(&run(&["info", path(&file), "--json"]));
    assert!(json.contains("\"title\":\"Hello\""), "{json}");
    assert!(json.contains("\"trapped\":\"True\""), "{json}");
    assert!(json.contains("\"extras\":{\"Custom\":\"value\"}"), "{json}");
}

#[test]
fn set_info_writes_and_clears_trapped_and_custom_entries() {
    let source = temp_file(
        "source.pdf",
        &pdf_with_info("<< /Title (Hello) /Trapped /True /Custom (value) >>"),
    );
    let out = temp_file("out.pdf", b"");
    assert_success(&run(&[
        "set-info",
        path(&source),
        "--trapped",
        "False",
        "--info-entry",
        "Custom=changed",
        "--info-entry",
        "Extra=a=b",
        "--remove-info-entry",
        "Absent",
        "--out",
        path(&out),
    ]));
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        document
            .info_fields()
            .expect("fields")
            .expect("present")
            .title
            .as_deref(),
        Some("Hello")
    );
    let extras = document.info_extras().expect("extras").expect("present");
    assert_eq!(extras.trapped, Some(pdf2::InfoTrapped::False));
    assert_eq!(
        extras.entries.get("Custom").map(String::as_str),
        Some("changed")
    );
    assert_eq!(extras.entries.get("Extra").map(String::as_str), Some("a=b"));

    let cleared = temp_file("cleared.pdf", b"");
    assert_success(&run(&[
        "set-info",
        path(&source),
        "--remove-info-entry",
        "Custom",
        "--out",
        path(&cleared),
    ]));
    let saved = std::fs::read(&cleared.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let extras = document.info_extras().expect("extras").expect("present");
    assert_eq!(extras.trapped, Some(pdf2::InfoTrapped::True));
    assert!(!extras.entries.contains_key("Custom"));
}

#[test]
fn info_refuses_a_bad_trapped_name() {
    let file = temp_file("bad.pdf", &pdf_with_info("<< /Trapped /Maybe >>"));
    let output = run(&["info", path(&file)]);
    assert_eq!(output.status.code(), Some(2));
    let output = run(&["info", path(&file), "--json"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn set_info_refuses_an_unknown_trapped_name() {
    let source = temp_file("source.pdf", &pdf_with_info("<< /Trapped /True >>"));
    let out = temp_file("out.pdf", b"");
    let output = run(&[
        "set-info",
        path(&source),
        "--trapped",
        "Maybe",
        "--out",
        path(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!out.0.metadata().map_or(true, |metadata| metadata.len() > 0));
}
