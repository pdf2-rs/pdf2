use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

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

fn temp_path(extension: &str) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-add-text-page-{}-{}.{extension}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

#[test]
fn add_text_page_appends_unicode_text_on_the_document_box() {
    let out = temp_path("pdf");
    let output = binary()
        .args([
            "add-text-page",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--text",
            "Привет, мир!",
            "--text",
            "你好，世界！",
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
    assert!(
        saved.starts_with(&std::fs::read(fixture("text.pdf")).expect("fixture")),
        "the update is incremental"
    );
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert_eq!(document.page_count().expect("pages"), 2);
    let original = document.page(0).expect("first page");
    assert!(
        document
            .extract_text(&original)
            .expect("extract first")
            .contains("Hello, PDF 2.0")
    );
    let added = document.page(1).expect("added page");
    assert_eq!(
        added.media_box.map(|rect| (rect.width(), rect.height())),
        Some((612.0, 792.0))
    );
    let text = document.extract_text(&added).expect("extract added");
    assert!(text.contains("Привет, мир!"), "{text:?}");
    assert!(text.contains("你好，世界！"), "{text:?}");
}

#[test]
fn add_text_page_accepts_json_lines_and_a_custom_page_box() {
    let spec = temp_path("json");
    std::fs::write(
        &spec.0,
        r#"[{"text":"مرحبا بالعالم!","x":56,"y":120,"size":18},{"text":"नमस्ते दुनिया!","x":56,"y":90,"size":16}]"#,
    )
    .expect("write spec");
    let out = temp_path("pdf");
    let output = binary()
        .args([
            "add-text-page",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--lines",
            spec.0.to_str().expect("utf-8"),
            "--width",
            "300",
            "--height",
            "200",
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
    let added = document.page(1).expect("added page");
    let rect = added.media_box.expect("media box");
    assert_eq!(
        (rect.x0, rect.y0, rect.x1, rect.y1),
        (0.0, 0.0, 300.0, 200.0)
    );
    let text = document.extract_text(&added).expect("extract added");
    assert!(text.contains("مرحبا بالعالم!"), "{text:?}");
    assert!(text.contains("नमस्ते दुनिया!"), "{text:?}");
}

#[test]
fn add_text_page_refusals_leave_out_unwritten() {
    let out = temp_path("pdf");
    let missing = binary()
        .args([
            "add-text-page",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(missing.status.code(), Some(1));
    assert!(!out.0.exists());

    let spec = temp_path("json");
    std::fs::write(&spec.0, r#"[{"text":"x","x":56,"y":10}]"#).expect("write bad spec");
    let bad_spec = binary()
        .args([
            "add-text-page",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--lines",
            spec.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(bad_spec.status.code(), Some(2));
    assert!(!out.0.exists());

    let emoji = binary()
        .args([
            "add-text-page",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--text",
            "😀🏽",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(emoji.status.code(), Some(2));
    assert!(!out.0.exists());
}
