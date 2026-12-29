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
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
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

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

#[test]
fn annotations_extract_appearance_roles_and_preserve_normal_output() {
    let file = temp("roles.pdf");
    std::fs::write(
        &file,
        pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
              /Annots [4 0 R 5 0 R 6 0 R] >>"
                .to_vec(),
            b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /AS /On \
              /AP << /N << /On 7 0 R /Off 8 0 R >> \
                       /R << /On 8 0 R /Off 7 0 R >> \
                       /D << /On 7 0 R >> >> >>"
                .to_vec(),
            b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
              /AP << /N 7 0 R /R 8 0 R >> >>"
                .to_vec(),
            b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /AP 42 >>".to_vec(),
            stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b"n"),
            stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b"r"),
        ]),
    )
    .expect("write fixture");

    let normal = run(&["annotations", path(&file), "--extract-appearance", "1"]);
    assert!(normal.status.success(), "stderr: {}", stderr(&normal));
    assert_eq!(normal.stdout, b"n");
    let explicit = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "1",
        "--role",
        "normal",
    ]);
    assert!(explicit.status.success(), "stderr: {}", stderr(&explicit));
    assert_eq!(explicit.stdout, normal.stdout);

    let rollover = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "1",
        "--role",
        "rollover",
    ]);
    assert!(rollover.status.success(), "stderr: {}", stderr(&rollover));
    assert_eq!(rollover.stdout, b"r");
    let rollover_json = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "1",
        "--role",
        "rollover",
        "--json",
    ]);
    assert!(
        rollover_json.status.success(),
        "stderr: {}",
        stderr(&rollover_json)
    );
    let text = stdout(&rollover_json);
    for expected in [
        "\"role\":\"rollover\"",
        "\"state\":\"On\"",
        "\"stream\":\"8 0\"",
        "\"data\":\"r\"",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    let normal_json = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "1",
        "--json",
    ]);
    assert!(
        normal_json.status.success(),
        "stderr: {}",
        stderr(&normal_json)
    );
    let text = stdout(&normal_json);
    assert!(text.contains("\"data\":\"n\""), "{text}");
    assert!(
        !text.contains("\"role\""),
        "normal JSON stays unchanged: {text}"
    );

    let down = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "1",
        "--role",
        "down",
    ]);
    assert!(down.status.success(), "stderr: {}", stderr(&down));
    assert_eq!(down.stdout, b"n");

    let direct_rollover = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "2",
        "--role",
        "rollover",
    ]);
    assert!(
        direct_rollover.status.success(),
        "stderr: {}",
        stderr(&direct_rollover)
    );
    assert_eq!(direct_rollover.stdout, b"r");

    let missing = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "2",
        "--role",
        "down",
    ]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("has no down appearance"),
        "{}",
        stderr(&missing)
    );

    let malformed = run(&[
        "annotations",
        path(&file),
        "--extract-appearance",
        "3",
        "--role",
        "rollover",
    ]);
    assert!(!malformed.status.success());
    assert!(
        stderr(&malformed).contains("malformed annotation /AP"),
        "{}",
        stderr(&malformed)
    );

    for (args, expected) in [
        (
            vec![
                "annotations",
                path(&file),
                "--extract-appearance",
                "1",
                "--role",
                "sideways",
            ],
            "`--role` must be normal, rollover or down, got `sideways`",
        ),
        (
            vec!["annotations", path(&file), "--role", "down"],
            "`--role` needs `--extract-appearance <n>`",
        ),
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(1));
        assert!(
            stderr(&output).contains(expected),
            "missing {expected:?} in {}",
            stderr(&output)
        );
    }
    let _ = std::fs::remove_file(&file);
}
