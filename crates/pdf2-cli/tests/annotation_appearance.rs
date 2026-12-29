use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn path(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

fn temp(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-annot-appearance-{}-{name}",
        std::process::id()
    ));
    path
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn annotations_extracts_selected_state_to_file_stdout_and_json() {
    let file = fixture("annotation-missing-state.pdf");
    let out = temp("on.bin");
    let output = run(&[
        "annotations",
        path(&file),
        "--page",
        "1",
        "--extract-appearance",
        "2",
        "--out",
        path(&out),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("23 bytes"), "{}", stdout(&output));
    assert_eq!(
        std::fs::read(&out).expect("written appearance"),
        b"0 1 0 rg 0 0 40 40 re f"
    );
    let _ = std::fs::remove_file(&out);

    let raw = run(&["annotations", path(&file), "--extract-appearance", "3"]);
    assert!(raw.status.success(), "stderr: {}", stderr(&raw));
    assert_eq!(raw.stdout, b"1 0 0 rg 0 0 40 40 re f");

    let json = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "2",
        "--out",
        path(&out),
        "--json",
    ]);
    assert!(json.status.success(), "stderr: {}", stderr(&json));
    let text = stdout(&json);
    for expected in [
        "\"page\":1",
        "\"annotation\":2",
        "\"state\":\"On\"",
        "\"stream\":\"5 0\"",
        "\"bbox\":[0, 0, 40, 40]",
        "\"matrix\":[1, 0, 0, 1, 0, 0]",
        "\"bytes\":23",
        "\"out\":",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    let _ = std::fs::remove_file(&out);

    let inline = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "2",
        "--json",
    ]);
    assert!(inline.status.success(), "stderr: {}", stderr(&inline));
    let text = stdout(&inline);
    assert!(
        text.contains("\"data\":\"0 1 0 rg 0 0 40 40 re f\""),
        "{text}"
    );
}

#[test]
fn annotations_extracts_direct_stream_and_reports_missing_and_usage() {
    let defaults = fixture("annotation-defaults.pdf");
    let out = temp("blue.bin");
    let output = run(&[
        "annotations",
        path(&defaults),
        "--page",
        "1",
        "--extract-appearance",
        "7",
        "--out",
        path(&out),
        "--json",
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("\"state\":null"), "{text}");
    assert!(text.contains("\"stream\":\"18 0\""), "{text}");
    assert!(text.contains("\"bbox\":[0, 0, 50, 50]"), "{text}");
    assert_eq!(
        std::fs::read(&out).expect("written appearance"),
        b"0 0 1 rg 0 0 50 50 re f"
    );
    let _ = std::fs::remove_file(&out);

    let missing_state = fixture("annotation-missing-state.pdf");
    let missing = run(&[
        "annotations",
        path(&missing_state),
        "--extract-appearance",
        "1",
    ]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("has no normal appearance"),
        "{}",
        stderr(&missing)
    );

    let page_only = run(&["annotations", path(&missing_state), "--page", "1"]);
    assert_eq!(page_only.status.code(), Some(1));
    assert!(
        stderr(&page_only).contains("`--page` needs `--extract-appearance <n>`"),
        "{}",
        stderr(&page_only)
    );
    let out_only = run(&[
        "annotations",
        path(&missing_state),
        "--out",
        path(&temp("unused.bin")),
    ]);
    assert_eq!(out_only.status.code(), Some(1));
    let zero = run(&[
        "annotations",
        path(&missing_state),
        "--extract-appearance",
        "0",
    ]);
    assert_eq!(zero.status.code(), Some(1));
}
