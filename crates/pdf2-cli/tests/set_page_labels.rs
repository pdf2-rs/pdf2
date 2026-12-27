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
        "pdf2-cli-labels-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn temp_with(suffix: &str, bytes: &[u8]) -> Temp {
    let file = temp(suffix);
    std::fs::write(&file.0, bytes).expect("write temp file");
    file
}

fn path(file: &Temp) -> &str {
    file.0.to_str().expect("utf-8")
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
fn set_page_labels_writes_a_decimal_range() {
    let out = temp("single.pdf");
    let output = run(&[
        "set-page-labels",
        fixture("calibration.pdf").to_str().expect("utf-8"),
        "--start",
        "1",
        "--style",
        "D",
        "--prefix",
        "p",
        "--out",
        path(&out),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let labels = document.page_labels().expect("labels");
    assert_eq!(labels.len(), 11);
    assert_eq!(labels[0], "p1");
    assert_eq!(labels[10], "p11");
}

#[test]
fn set_page_labels_ranges_round_trip_through_page_label_ranges() {
    let ranges = temp_with(
        "ranges.json",
        br#"[
            {"start": 0, "style": "D", "prefix": "Cover", "first": 1},
            {"start": 1, "style": "r", "prefix": "p-", "first": 3},
            {"start": 5, "style": "A", "prefix": "App-", "first": 2}
        ]"#,
    );
    let out = temp("ranges-out.pdf");
    let output = run(&[
        "set-page-labels",
        fixture("calibration.pdf").to_str().expect("utf-8"),
        "--ranges",
        path(&ranges),
        "--out",
        path(&out),
        "--json",
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("\"ranges\":3"),
        "{}",
        stdout(&output)
    );

    let listed = run(&["page-label-ranges", path(&out), "--json"]);
    assert!(listed.status.success(), "stderr: {}", stderr(&listed));
    let text = stdout(&listed);
    let expected = concat!(
        r#"{"start":0,"style":"D","prefix":"Cover","first":1},"#,
        r#"{"start":1,"style":"r","prefix":"p-","first":3},"#,
        r#"{"start":5,"style":"A","prefix":"App-","first":2}"#,
    );
    assert!(text.contains(expected), "{text}");

    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let labels = document.page_labels().expect("labels");
    assert_eq!(labels.len(), 11);
    assert_eq!(labels[0], "Cover1");
    assert_eq!(labels[1], "p-iii");
    assert_eq!(labels[5], "App-B");
    assert_eq!(labels[10], "App-G");
}

#[test]
fn set_page_labels_ranges_accepts_omitted_optional_fields() {
    let ranges = temp_with("minimal.json", br#"[{"start": 2}]"#);
    let out = temp("minimal-out.pdf");
    let output = run(&[
        "set-page-labels",
        fixture("calibration.pdf").to_str().expect("utf-8"),
        "--ranges",
        path(&ranges),
        "--out",
        path(&out),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let listed = run(&["page-label-ranges", path(&out), "--json"]);
    assert!(listed.status.success(), "stderr: {}", stderr(&listed));
    let text = stdout(&listed);
    assert!(
        text.contains(r#"{"start":2,"style":null,"prefix":null,"first":1}"#),
        "{text}"
    );
}

#[test]
fn set_page_labels_refuses_bad_ranges_and_leaves_out_untouched() {
    let long_prefix = format!("[{{\"start\":0,\"prefix\":\"{}\"}}]", "p".repeat(4097));
    let cases: &[(&str, &str)] = &[
        ("malformed", "["),
        ("object", r#"{"start": 0}"#),
        ("empty", "[]"),
        (
            "duplicate-start",
            r#"[{"start":0,"style":"D"},{"start":0,"style":"R"}]"#,
        ),
        ("missing-start", r#"[{"style":"D"}]"#),
        ("negative-start", r#"[{"start":-1}]"#),
        ("fractional-start", r#"[{"start":0.5}]"#),
        ("string-start", r#"[{"start":"0"}]"#),
        ("unknown-style", r#"[{"start":0,"style":"X"}]"#),
        ("zero-first", r#"[{"start":0,"first":0}]"#),
        ("unknown-field", r#"[{"start":0,"bogus":1}]"#),
        ("duplicate-field", r#"[{"start":0,"start":1}]"#),
        ("past-last-page", r#"[{"start":11}]"#),
        ("long-prefix", long_prefix.as_str()),
    ];
    for (name, json) in cases {
        let ranges = temp_with(&format!("{name}.json"), json.as_bytes());
        let out = temp(&format!("{name}-out.pdf"));
        let output = run(&[
            "set-page-labels",
            fixture("calibration.pdf").to_str().expect("utf-8"),
            "--ranges",
            path(&ranges),
            "--out",
            path(&out),
        ]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{name}: stdout: {}, stderr: {}",
            stdout(&output),
            stderr(&output)
        );
        assert!(!out.0.exists(), "{name}: refused command wrote output");
        assert!(
            !stderr(&output).trim().is_empty(),
            "{name}: no error message"
        );
    }

    let existing = temp_with("existing.pdf", b"sentinel");
    let ranges = temp_with("bad-existing.json", br#"[{"start":0},{"start":0}]"#);
    let output = run(&[
        "set-page-labels",
        fixture("calibration.pdf").to_str().expect("utf-8"),
        "--ranges",
        path(&ranges),
        "--out",
        path(&existing),
    ]);
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert_eq!(
        std::fs::read(&existing.0).expect("read existing"),
        b"sentinel"
    );

    let absent = temp("absent.json");
    let missing = temp("missing-out.pdf");
    let output = run(&[
        "set-page-labels",
        fixture("calibration.pdf").to_str().expect("utf-8"),
        "--ranges",
        path(&absent),
        "--out",
        path(&missing),
    ]);
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert!(!missing.0.exists());
}

#[test]
fn set_page_labels_ranges_excludes_single_range_flags() {
    let ranges = temp_with("mixed.json", br#"[{"start":0,"style":"D"}]"#);
    let input = fixture("calibration.pdf");
    let input = input.to_str().expect("utf-8");
    let flags: &[&[&str]] = &[
        &["--start", "1"],
        &["--style", "D"],
        &["--prefix", "p"],
        &["--first", "2"],
    ];
    for flag in flags {
        let out = temp("mixed-out.pdf");
        let mut args = vec![
            "set-page-labels",
            input,
            "--ranges",
            path(&ranges),
            "--out",
            path(&out),
        ];
        args.extend_from_slice(flag);
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{flag:?}: stdout: {}, stderr: {}",
            stdout(&output),
            stderr(&output)
        );
        assert!(!out.0.exists(), "{flag:?}: refused command wrote output");
    }

    let output = run(&["set-page-labels", input, "--ranges", path(&ranges)]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
}
