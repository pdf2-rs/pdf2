//! CLI tests for catalog language, marked flag and open-action authoring.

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

fn temp(suffix: &str) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-authoring-catalog-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn write_temp(suffix: &str, bytes: &[u8]) -> Temp {
    let file = temp(suffix);
    std::fs::write(&file.0, bytes).expect("write temp file");
    file
}

fn pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn assert_ok(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn refused(args: &[&str], code: i32, out: &Temp) {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.0.exists(), "refused command wrote output");
}

#[test]
fn language_set_and_clear_round_trip() {
    let input = write_temp("lang.pdf", &pdf());
    let out = temp("lang-out.pdf");
    assert_ok(&run(&[
        "set-language",
        input.0.to_str().expect("utf-8"),
        "--language",
        "de-DE",
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    let document = pdf2::Document::open(std::fs::read(&out.0).expect("read")).expect("reopen");
    assert_eq!(
        document.document_language().expect("lang"),
        Some("de-DE".to_owned())
    );
    let cleared = temp("lang-cleared.pdf");
    assert_ok(&run(&[
        "clear-language",
        out.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&cleared.0).expect("read")).expect("reopen");
    assert_eq!(document.document_language().expect("lang"), None);
    let refused_out = temp("lang-bad.pdf");
    refused(
        &[
            "set-language",
            input.0.to_str().expect("utf-8"),
            "--out",
            refused_out.0.to_str().expect("utf-8"),
        ],
        1,
        &refused_out,
    );
}

#[test]
fn marked_set_and_clear_round_trip() {
    let input = write_temp("marked.pdf", &pdf());
    let out = temp("marked-out.pdf");
    assert_ok(&run(&[
        "set-marked",
        input.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&out.0).expect("read")).expect("reopen");
    assert!(document.is_tagged().expect("tagged"));
    let cleared = temp("marked-cleared.pdf");
    assert_ok(&run(&[
        "set-marked",
        out.0.to_str().expect("utf-8"),
        "--off",
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&cleared.0).expect("read")).expect("reopen");
    assert!(!document.is_tagged().expect("tagged"));
    assert!(
        !document
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"MarkInfo")
    );
}

#[test]
fn open_action_page_uri_and_clear_round_trip() {
    let input = write_temp("action.pdf", &pdf());
    let page_out = temp("action-page.pdf");
    assert_ok(&run(&[
        "set-open-action",
        input.0.to_str().expect("utf-8"),
        "--page",
        "2",
        "--out",
        page_out.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&page_out.0).expect("read")).expect("reopen");
    assert!(matches!(
        document.open_action().expect("open action"),
        Some(pdf2::LinkAction::GoTo(destination)) if destination.page == Some(1)
    ));

    let uri_out = temp("action-uri.pdf");
    assert_ok(&run(&[
        "set-open-action",
        page_out.0.to_str().expect("utf-8"),
        "--uri",
        "https://example.org/",
        "--out",
        uri_out.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&uri_out.0).expect("read")).expect("reopen");
    assert!(matches!(
        document.open_action().expect("open action"),
        Some(pdf2::LinkAction::Uri(uri)) if uri == "https://example.org/"
    ));

    let cleared = temp("action-cleared.pdf");
    assert_ok(&run(&[
        "clear-open-action",
        uri_out.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&cleared.0).expect("read")).expect("reopen");
    assert_eq!(document.open_action().expect("open action"), None);

    let refused_out = temp("action-bad.pdf");
    refused(
        &[
            "set-open-action",
            input.0.to_str().expect("utf-8"),
            "--uri",
            "https://example.org/",
            "--page",
            "1",
            "--out",
            refused_out.0.to_str().expect("utf-8"),
        ],
        1,
        &refused_out,
    );
    refused(
        &[
            "set-open-action",
            input.0.to_str().expect("utf-8"),
            "--page",
            "9",
            "--out",
            refused_out.0.to_str().expect("utf-8"),
        ],
        2,
        &refused_out,
    );
}
