//! CLI tests for catalog requirements and page piece-info authoring.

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
        "pdf2-cli-authoring-pdfmeta-{}-{}-{suffix}",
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
        "<< /Type /Catalog /Pages 2 0 R /Lang (en-US) >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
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
fn requirements_round_trip_and_clear() {
    let input = write_temp("requirements.pdf", &pdf());
    let list = write_temp(
        "requirements.json",
        br#"[
            {"requirementType":"Requirement","subtype":"PDFA","version":"1","info":"Archive"},
            {"subtype":"Other"}
        ]"#,
    );
    let out = temp("out.pdf");
    let output = run(&[
        "set-requirements",
        input.0.to_str().expect("utf-8"),
        "--requirements",
        list.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"requirements\":2"), "{stdout}");
    let read = assert_ok(&run(&[
        "requirements",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(
        read.contains("\"requirementType\":\"Requirement\""),
        "{read}"
    );
    assert!(read.contains("\"subtype\":\"PDFA\""), "{read}");
    assert!(read.contains("\"version\":\"1\""), "{read}");
    assert!(read.contains("\"info\":\"Archive\""), "{read}");
    assert!(read.contains("\"subtype\":\"Other\""), "{read}");

    let cleared = temp("cleared.pdf");
    let output = run(&[
        "clear-requirements",
        out.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let read = assert_ok(&run(&[
        "requirements",
        cleared.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(read.contains("\"requirements\":[]"), "{read}");

    let failed = temp("bad.pdf");
    let bad = write_temp("bad-req.json", br#"{"subtype":"PDFA"}"#);
    refused(
        &[
            "set-requirements",
            input.0.to_str().expect("utf-8"),
            "--requirements",
            bad.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    let empty = write_temp("empty-req.json", br#"[{"subtype":""}]"#);
    refused(
        &[
            "set-requirements",
            input.0.to_str().expect("utf-8"),
            "--requirements",
            empty.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &["clear-requirements", input.0.to_str().expect("utf-8")],
        1,
        &failed,
    );
}

#[test]
fn piece_info_writes_reads_and_clears_entries() {
    let input = write_temp("piece.pdf", &pdf());
    let data = write_temp("private.bin", b"hello piece");
    let out = temp("out.pdf");
    let output = run(&[
        "set-piece-info",
        input.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--application",
        "Writer",
        "--data-file",
        data.0.to_str().expect("utf-8"),
        "--last-modified",
        "D:20261221120000Z",
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"application\":\"Writer\""), "{stdout}");
    assert!(stdout.contains("\"privateType\":\"stream\""), "{stdout}");
    assert!(stdout.contains("\"bytes\":11"), "{stdout}");
    let read = assert_ok(&run(&[
        "pieces",
        out.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--json",
    ]));
    assert!(read.contains("\"application\":\"Writer\""), "{read}");
    assert!(
        read.contains("\"lastModified\":\"D:20261221120000Z\""),
        "{read}"
    );
    assert!(read.contains("\"privateType\":\"stream\""), "{read}");

    let both = temp("both.pdf");
    let output = run(&[
        "set-piece-info",
        out.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--application",
        "Other",
        "--data-file",
        data.0.to_str().expect("utf-8"),
        "--out",
        both.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let cleared_one = temp("cleared-one.pdf");
    let output = run(&[
        "clear-piece-info",
        both.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--application",
        "Writer",
        "--out",
        cleared_one.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"application\":\"Writer\""), "{stdout}");
    let read = assert_ok(&run(&[
        "pieces",
        cleared_one.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--json",
    ]));
    assert!(!read.contains("Writer"), "{read}");
    assert!(read.contains("\"application\":\"Other\""), "{read}");

    let cleared_all = temp("cleared-all.pdf");
    let output = run(&[
        "clear-piece-info",
        cleared_one.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--out",
        cleared_all.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let read = assert_ok(&run(&[
        "pieces",
        cleared_all.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--json",
    ]));
    assert!(read.contains("\"pieces\":[]"), "{read}");

    let failed = temp("bad.pdf");
    refused(
        &[
            "set-piece-info",
            input.0.to_str().expect("utf-8"),
            "--page",
            "9",
            "--application",
            "Writer",
            "--data-file",
            data.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &[
            "set-piece-info",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--application",
            "Writer",
            "--data-file",
            "definitely-missing.bin",
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &[
            "set-piece-info",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--application",
            "Writer",
            "--data-file",
            data.0.to_str().expect("utf-8"),
            "--last-modified",
            "not-a-date",
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &[
            "set-piece-info",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--application",
            "",
            "--data-file",
            data.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &[
            "set-piece-info",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--application",
            "Writer",
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        1,
        &failed,
    );
}
