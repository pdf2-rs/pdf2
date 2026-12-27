//! CLI round-trip, rendering and refusal tests for the page content authoring
//! commands: `replace-page-content`, `append-page-content`,
//! `prepend-page-content` and `clear-page-content`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(suffix: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "pdf2-cli-page-content-{}-{}-{suffix}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path(name);
        std::fs::write(&path, bytes).expect("write temp file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn s(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

fn stream(content: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    out.extend_from_slice(content);
    out.extend_from_slice(b"\nendstream");
    out
}

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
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

const OLD_TEXT: &[u8] = b"BT /F1 12 Tf 10 50 Td (Old) Tj ET";
const BLUE_BLOCK: &[u8] = b"0 0 1 rg 0 0 60 100 re f";

fn two_pages() -> Vec<u8> {
    pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Resources << /Font << /F1 4 0 R >> >> /Contents 6 0 R >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 7 0 R >>".to_vec(),
        stream(OLD_TEXT),
        stream(BLUE_BLOCK),
    ])
}

/// Build command arguments for one page content command.
fn args(
    command: &str,
    input: &Path,
    page: Option<&str>,
    content: Option<&Path>,
    out: Option<&Path>,
    extra: &[&str],
) -> Vec<String> {
    let mut args = vec![command.to_owned(), s(input).to_owned()];
    if let Some(page) = page {
        args.extend(["--page".to_owned(), page.to_owned()]);
    }
    if let Some(content) = content {
        args.extend(["--content-file".to_owned(), s(content).to_owned()]);
    }
    if let Some(out) = out {
        args.extend(["--out".to_owned(), s(out).to_owned()]);
    }
    args.extend(extra.iter().map(|value| (*value).to_owned()));
    args
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn run_owned(args: &[String]) -> Output {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run(&refs)
}

fn success(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn refused_args(args: &[String], code: i32, out: &Path) {
    let output = run_owned(args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "args: {args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read(out).expect("read --out"),
        b"keep me",
        "a refusal changed --out: {args:?}"
    );
}

fn reopened(path: &Path) -> pdf2::Document {
    pdf2::Document::open(std::fs::read(path).expect("read output")).expect("reopen output")
}

fn render(document: &pdf2::Document, page: usize) -> pdf2_render::RenderedPage {
    pdf2_render::render_page_number(document, page, &pdf2_render::RenderOptions::default())
        .expect("render page")
}

fn is_red(pixel: [u8; 4]) -> bool {
    pixel[0] > 180 && pixel[1] < 80 && pixel[2] < 80
}

fn is_blue(pixel: [u8; 4]) -> bool {
    pixel[2] > 180 && pixel[0] < 80 && pixel[1] < 80
}

#[test]
fn replace_page_content_writes_raw_bytes_and_keeps_resources() {
    let dir = TempDir::new("replace");
    let input = dir.write("input.pdf", &two_pages());
    let content_bytes =
        b"% raw \xff\xfe\n1 0 0 rg 10 10 30 30 re f\nBT /F1 12 Tf 10 60 Td (Replaced) Tj ET";
    let content = dir.write("content.bin", content_bytes);
    let out = dir.path("out.pdf");
    let stdout = success(&run_owned(&args(
        "replace-page-content",
        &input,
        Some("1"),
        Some(&content),
        Some(&out),
        &["--json"],
    )));
    assert!(stdout.contains("\"page\":1"), "{stdout}");
    assert!(
        stdout.contains(&format!("\"bytes\":{}", content_bytes.len())),
        "{stdout}"
    );

    let document = reopened(&out);
    let page = document.page(0).expect("page");
    assert_eq!(
        document.page_content(&page).expect("content"),
        content_bytes
    );
    assert!(document.page_has_resources(0).expect("resources"));
    assert_eq!(document.page_resource_count(0).expect("count"), 1);
    assert_eq!(document.extract_text(&page).expect("text"), "Replaced");
    let rendered = render(&document, 0);
    assert!(
        is_red(rendered.canvas.pixel(25, 74).expect("inside")),
        "replaced fill"
    );

    let human_out = dir.path("human.pdf");
    let human = success(&run_owned(&args(
        "replace-page-content",
        &input,
        Some("1"),
        Some(&content),
        Some(&human_out),
        &[],
    )));
    assert!(human.contains("page 1 content replaced"), "{human}");
    assert!(
        human.contains(&format!("({} bytes)", content_bytes.len())),
        "{human}"
    );
}

#[test]
fn append_page_content_adds_a_stream_and_keeps_resources() {
    let dir = TempDir::new("append");
    let input = dir.write("input.pdf", &two_pages());
    let content_bytes = b"1 0 0 rg 10 10 30 30 re f";
    let content = dir.write("content.txt", content_bytes);
    let out = dir.path("out.pdf");
    let stdout = success(&run_owned(&args(
        "append-page-content",
        &input,
        Some("1"),
        Some(&content),
        Some(&out),
        &["--json"],
    )));
    assert!(stdout.contains("\"page\":1"), "{stdout}");
    assert!(
        stdout.contains(&format!("\"bytes\":{}", content_bytes.len())),
        "{stdout}"
    );

    let document = reopened(&out);
    let page = document.page(0).expect("page");
    let mut expected = OLD_TEXT.to_vec();
    expected.push(b'\n');
    expected.extend_from_slice(content_bytes);
    assert_eq!(document.page_content(&page).expect("content"), expected);
    assert!(document.page_has_resources(0).expect("resources"));
    assert_eq!(document.extract_text(&page).expect("text"), "Old");
    let rendered = render(&document, 0);
    assert!(
        is_red(rendered.canvas.pixel(25, 74).expect("inside")),
        "appended fill"
    );
}

#[test]
fn prepend_page_content_inserts_its_stream_before_existing_content() {
    let dir = TempDir::new("prepend");
    let input = dir.write("input.pdf", &two_pages());
    let content_bytes = b"1 0 0 rg 0 0 100 100 re f";
    let content = dir.write("content.txt", content_bytes);
    let out = dir.path("out.pdf");
    let human = success(&run_owned(&args(
        "prepend-page-content",
        &input,
        Some("2"),
        Some(&content),
        Some(&out),
        &[],
    )));
    assert!(human.contains("page 2 content prepended"), "{human}");

    let document = reopened(&out);
    let page = document.page(1).expect("page");
    let mut expected = content_bytes.to_vec();
    expected.push(b'\n');
    expected.extend_from_slice(BLUE_BLOCK);
    assert_eq!(document.page_content(&page).expect("content"), expected);
    let rendered = render(&document, 1);
    assert!(
        is_blue(rendered.canvas.pixel(20, 49).expect("inside")),
        "old paint on top"
    );
    assert!(
        is_red(rendered.canvas.pixel(80, 49).expect("inside")),
        "new paint underneath"
    );
}

#[test]
fn clear_page_content_removes_streams_and_keeps_boxes_and_resources() {
    let dir = TempDir::new("clear");
    let input = dir.write("input.pdf", &two_pages());
    let out = dir.path("out.pdf");
    let stdout = success(&run_owned(&args(
        "clear-page-content",
        &input,
        Some("1"),
        None,
        Some(&out),
        &["--json"],
    )));
    assert!(stdout.contains("\"page\":1"), "{stdout}");
    assert!(!stdout.contains("\"bytes\""), "{stdout}");

    let document = reopened(&out);
    let page = document.page(0).expect("page");
    assert!(document.page_content(&page).expect("content").is_empty());
    assert!(!document.page_has_content(0).expect("content flag"));
    assert!(document.page_has_resources(0).expect("resources"));
    assert_eq!(document.page_resource_count(0).expect("count"), 1);
    assert!(
        document
            .page_boxes(&page)
            .expect("boxes")
            .media_box
            .is_some()
    );
    assert!(render(&document, 0).canvas.is_blank());

    let human_out = dir.path("human.pdf");
    let human = success(&run_owned(&args(
        "clear-page-content",
        &input,
        Some("2"),
        None,
        Some(&human_out),
        &[],
    )));
    assert!(human.contains("page 2 content cleared"), "{human}");
    let document = reopened(&human_out);
    assert!(
        document
            .page_content(&document.page(1).expect("page"))
            .expect("content")
            .is_empty()
    );
}

#[test]
fn page_content_commands_round_trip_an_encrypted_document_with_password() {
    let dir = TempDir::new("encrypted");
    let input =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/encrypted-r6.pdf");
    let content = dir.write("content.txt", b"q Q");
    let out = dir.path("out.pdf");
    success(&run_owned(&args(
        "replace-page-content",
        &input,
        Some("1"),
        Some(&content),
        Some(&out),
        &["--password", "user"],
    )));
    let saved = std::fs::read(&out).expect("read output");
    let document = pdf2::Document::open_with_password(saved, b"user").expect("reopen encrypted");
    let page = document.page(0).expect("page");
    assert_eq!(document.page_content(&page).expect("content"), b"q Q");

    let failed_out = dir.write("failed.pdf", b"keep me");
    refused_args(
        &args(
            "replace-page-content",
            &input,
            Some("1"),
            Some(&content),
            Some(&failed_out),
            &["--password", "wrong"],
        ),
        2,
        &failed_out,
    );
}

#[test]
fn page_content_commands_refuse_bad_arguments_and_keep_files() {
    let dir = TempDir::new("refusals");
    let input_bytes = two_pages();
    let input = dir.write("input.pdf", &input_bytes);
    let content = dir.write("content.txt", b"q Q");
    let out = dir.write("existing.pdf", b"keep me");
    let missing_content = dir.path("missing-content.txt");
    let missing_input = dir.path("missing.pdf");
    let mut cases: Vec<(Vec<String>, i32)> = Vec::new();
    for command in [
        "replace-page-content",
        "append-page-content",
        "prepend-page-content",
        "clear-page-content",
    ] {
        let content_arg = (command != "clear-page-content").then_some(content.as_path());
        let bad = if command == "append-page-content" {
            "one"
        } else {
            "0"
        };
        cases.push((
            args(command, &input, Some(bad), content_arg, Some(&out), &[]),
            1,
        ));
        cases.push((
            args(command, &input, Some("3"), content_arg, Some(&out), &[]),
            2,
        ));
    }
    for command in [
        "replace-page-content",
        "append-page-content",
        "prepend-page-content",
    ] {
        cases.push((args(command, &input, Some("1"), None, Some(&out), &[]), 1));
        cases.push((
            args(
                command,
                &input,
                Some("1"),
                Some(&missing_content),
                Some(&out),
                &[],
            ),
            2,
        ));
    }
    cases.push((
        args(
            "replace-page-content",
            &missing_input,
            Some("1"),
            Some(&content),
            Some(&out),
            &[],
        ),
        2,
    ));
    cases.push((
        args(
            "clear-page-content",
            &input,
            Some("1"),
            Some(&content),
            Some(&out),
            &[],
        ),
        1,
    ));
    cases.push((
        args(
            "replace-page-content",
            &input,
            Some("1"),
            Some(&content),
            None,
            &[],
        ),
        1,
    ));
    for (case, code) in &cases {
        refused_args(case, *code, &out);
    }

    let fresh = dir.path("fresh.pdf");
    let output = run_owned(&args(
        "replace-page-content",
        &input,
        Some("3"),
        Some(&content),
        Some(&fresh),
        &[],
    ));
    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!fresh.exists(), "a refusal created --out");
    assert_eq!(std::fs::read(&input).expect("read input"), input_bytes);
}

#[test]
fn usage_lists_the_page_content_commands() {
    let stdout = success(&run(&["--help"]));
    for command in [
        "replace-page-content",
        "append-page-content",
        "prepend-page-content",
        "clear-page-content",
    ] {
        assert!(stdout.contains(command), "usage omits `{command}`");
    }
}
