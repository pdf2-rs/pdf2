use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{AttachmentParameters, Document, MutableDocument};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-verify-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn plain() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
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

fn md5_hello() -> Vec<u8> {
    vec![
        0x5d, 0x41, 0x40, 0x2a, 0xbc, 0x4b, 0x2a, 0x76, 0xb9, 0x71, 0x9d, 0x91, 0x10, 0x17, 0xc5,
        0x92,
    ]
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn attachments_verify_reports_matches_and_mismatches() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("report.txt", b"hello", Some("desc"))
        .expect("attaches");
    edit.set_attachment_parameters(
        "report.txt",
        &AttachmentParameters {
            size: Some(5),
            checksum: Some(md5_hello()),
            ..AttachmentParameters::default()
        },
    )
    .expect("sets parameters");
    let file = temp_file("good.pdf", &edit.save_incremental().expect("saves"));
    let path = file.to_str().expect("path");
    let output = run(&["attachments", path, "--verify", "report.txt"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("size: 5 (computed 5, matches: yes)"),
        "{text}"
    );
    assert!(
        text.contains("checksum: 5d41402abc4b2a76b9719d911017c592"),
        "{text}"
    );
    let output = run(&["attachments", path, "--verify", "report.txt", "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"size\":5"), "{text}");
    assert!(text.contains("\"computedSize\":5"), "{text}");
    assert!(text.contains("\"sizeMatches\":true"), "{text}");
    assert!(
        text.contains("\"computedChecksum\":\"5d41402abc4b2a76b9719d911017c592\""),
        "{text}"
    );
    assert!(text.contains("\"checksumMatches\":true"), "{text}");
    let output = run(&["attachments", path, "--verify", "missing.txt"]);
    assert_eq!(output.status.code(), Some(2));

    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("report.txt", b"hello", None)
        .expect("attaches");
    edit.set_attachment_parameters(
        "report.txt",
        &AttachmentParameters {
            size: Some(4),
            checksum: Some(b"abcd".to_vec()),
            ..AttachmentParameters::default()
        },
    )
    .expect("sets parameters");
    let file = temp_file("tampered.pdf", &edit.save_incremental().expect("saves"));
    let path = file.to_str().expect("path");
    let output = run(&["attachments", path, "--verify", "report.txt", "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"size\":4"), "{text}");
    assert!(text.contains("\"sizeMatches\":false"), "{text}");
    assert!(text.contains("\"checksum\":\"61626364\""), "{text}");
    assert!(text.contains("\"checksumMatches\":false"), "{text}");
}
