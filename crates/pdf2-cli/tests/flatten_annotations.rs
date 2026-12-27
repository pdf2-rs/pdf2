//! The `flatten-annotations` CLI command: page and all-page flattening,
//! rendered pixel preservation, counts and refusals.

use std::path::PathBuf;
use std::process::{Command, Output};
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

fn temp(suffix: &str) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-flatten-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn run(args: &[String]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn path(temp: &Temp) -> String {
    temp.0.to_str().expect("utf-8 path").to_owned()
}

fn fixture_path(name: &str) -> String {
    fixture(name).to_str().expect("utf-8 path").to_owned()
}

fn render(input: &str, page: usize, out: &Temp) {
    let output = run(&[
        "render".into(),
        input.to_owned(),
        "--page".into(),
        page.to_string(),
        "--scale".into(),
        "2".into(),
        "--out".into(),
        path(out),
    ]);
    success(&output);
    assert!(out.0.exists(), "render wrote no PNG");
}

fn refused(input: &str, command: &[&str], code: i32) {
    let out = temp("refused.pdf");
    let mut args = vec![command[0].to_owned(), input.to_owned()];
    args.extend(command[1..].iter().map(|value| (*value).to_owned()));
    args.push("--out".to_owned());
    args.push(path(&out));
    let output = binary().args(&args).output().expect("spawn pdf2");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(code),
        "args {args:?} gave {stderr}"
    );
    assert!(!out.0.exists(), "output written for {args:?}");
    assert!(stderr.contains("error:"), "missing error prefix: {stderr}");
}

#[test]
fn flatten_page_removes_annotations_preserves_pixels_and_reports_zero_again() {
    let input = fixture_path("colour-spaces.pdf");
    let before = temp("before.png");
    render(&input, 5, &before);

    let out = temp("flattened.pdf");
    let output = run(&[
        "flatten-annotations".into(),
        input.clone(),
        "--page".into(),
        "5".into(),
        "--out".into(),
        path(&out),
        "--json".into(),
    ]);
    success(&output);
    let report = stdout(&output);
    assert!(report.contains("\"page\":5"), "{report}");
    assert!(report.contains("\"flattened\":2"), "{report}");

    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert_eq!(document.page_count().expect("pages"), 5);
    assert!(
        document
            .page_annotation_details(4)
            .expect("details")
            .is_empty()
    );
    assert!(document.annotations().expect("annotations").is_empty());

    let after = temp("after.png");
    render(&path(&out), 5, &after);
    assert_eq!(
        std::fs::read(&before.0).expect("read before"),
        std::fs::read(&after.0).expect("read after")
    );

    let second = temp("second.pdf");
    let output = run(&[
        "flatten-annotations".into(),
        path(&out),
        "--page".into(),
        "5".into(),
        "--out".into(),
        path(&second),
    ]);
    success(&output);
    assert!(
        stdout(&output).contains("flattened 0 annotation(s) on page 5"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn flatten_all_reports_pages_and_count_and_is_idempotent() {
    let input = fixture_path("colour-spaces.pdf");
    let out = temp("all.pdf");
    let output = run(&[
        "flatten-annotations".into(),
        input,
        "--all".into(),
        "--out".into(),
        path(&out),
        "--json".into(),
    ]);
    success(&output);
    let report = stdout(&output);
    assert!(report.contains("\"pages\":5"), "{report}");
    assert!(report.contains("\"flattened\":2"), "{report}");
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert!(document.annotations().expect("annotations").is_empty());

    let second = temp("all-second.pdf");
    let output = run(&[
        "flatten-annotations".into(),
        path(&out),
        "--all".into(),
        "--out".into(),
        path(&second),
    ]);
    success(&output);
    assert!(
        stdout(&output).contains("flattened 0 annotation(s) on 5 page(s)"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn flatten_annotations_opens_encrypted_input_with_password() {
    let input = fixture_path("encrypted-r6.pdf");
    let out = temp("encrypted.pdf");
    let output = run(&[
        "flatten-annotations".into(),
        input.clone(),
        "--all".into(),
        "--out".into(),
        path(&out),
        "--password".into(),
        "user".into(),
        "--json".into(),
    ]);
    success(&output);
    assert!(
        stdout(&output).contains("\"flattened\":0"),
        "{}",
        stdout(&output)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    pdf2::Document::open_with_password(saved, b"user").expect("reopen encrypted");

    let refused_out = temp("encrypted-wrong.pdf");
    let output = run(&[
        "flatten-annotations".into(),
        input,
        "--all".into(),
        "--out".into(),
        path(&refused_out),
        "--password".into(),
        "wrong".into(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused_out.0.exists());
}

#[test]
fn flatten_annotations_refuses_selection_out_of_range_and_failed_saves() {
    let input = fixture_path("colour-spaces.pdf");
    refused(&input, &["flatten-annotations"], 1);
    refused(&input, &["flatten-annotations", "--page", "5", "--all"], 1);
    refused(&input, &["flatten-annotations", "--page", "0"], 1);
    refused(&input, &["flatten-annotations", "--page", "x"], 1);
    refused(
        &input,
        &["flatten-annotations", "--page", "5", "--bogus"],
        1,
    );
    refused(&input, &["flatten-annotations", "--page", "6"], 2);
    refused(&input, &["flatten-annotations", "--all", "--page"], 1);

    let missing_out = run(&[
        "flatten-annotations".into(),
        input.clone(),
        "--page".into(),
        "5".into(),
    ]);
    assert_eq!(missing_out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing_out.stderr).contains("needs `--out <path>`"),
        "{}",
        String::from_utf8_lossy(&missing_out.stderr)
    );

    let missing_file = run(&["flatten-annotations".into(), "--page".into(), "5".into()]);
    assert_eq!(missing_file.status.code(), Some(1));

    let mut missing_parent = std::env::temp_dir();
    missing_parent.push(format!(
        "pdf2-cli-flatten-{}-missing-dir/out.pdf",
        std::process::id()
    ));
    let output = run(&[
        "flatten-annotations".into(),
        input,
        "--page".into(),
        "5".into(),
        "--out".into(),
        missing_parent.to_str().expect("utf-8 path").to_owned(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("error:"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!missing_parent.exists(), "partial output left behind");
}
