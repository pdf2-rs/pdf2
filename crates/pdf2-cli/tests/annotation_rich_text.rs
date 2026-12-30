use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{Document, MAX_RICH_TEXT_BYTES};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-annrc-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn pdf(objects: &[&str]) -> Vec<u8> {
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

fn fixture() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /Contents (keep) >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn annotation_properties_command_sets_clears_and_refuses_rich_text() {
    let file = temp_file("annotations.pdf", &fixture());
    let spec = temp_file("rich-text.json", br#"{"richText":"<p>Hi</p>"}"#);
    let out = temp_file("rich-text-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let rich = document.page_annotation_rich_text(0).expect("reads");
    assert_eq!(
        rich[0].as_ref().map(|entry| entry.text.as_str()),
        Some("<p>Hi</p>")
    );
    assert_eq!(
        document.page_annotation_details(0).expect("details")[0]
            .contents
            .as_deref(),
        Some("keep")
    );

    let clear = temp_file("clear.json", br#"{"richText":null}"#);
    let cleared = temp_file("rich-text-cleared.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        clear.to_str().expect("path"),
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(
        document.page_annotation_rich_text(0).expect("reads")[0],
        None
    );

    let oversized = format!(
        "{{\"richText\":\"{}\"}}",
        "x".repeat(MAX_RICH_TEXT_BYTES + 1)
    );
    let bad = temp_file("bad.json", oversized.as_bytes());
    let refused = temp_file("refused.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused.exists() || std::fs::read(&refused).expect("read").is_empty());
}
