//! A PDF can carry ANSI/OSC escape sequences in any string it controls
//! (CWE-150). Human-readable output must neutralize them; JSON output must
//! keep escaping them instead.
//!
//! PDF strings are byte strings: a raw ESC byte is read through PDFDocEncoding
//! (where it is a dead accent), so the injection vector is a UTF-16BE string
//! behind its byte order mark (ISO 32000-1 7.9.2), which decodes to arbitrary
//! Unicode including U+001B.

use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-cli-term-safe-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

/// A PDF string literal holding `text` as UTF-16BE behind its BOM, written
/// with octal escapes so the fixture stays printable.
fn utf16_string(text: &str) -> String {
    let mut out = String::from("(");
    for byte in [0xFE, 0xFF]
        .iter()
        .copied()
        .chain(text.encode_utf16().flat_map(|unit| unit.to_be_bytes()))
    {
        out.push_str(&format!("\\{byte:03o}"));
    }
    out.push(')');
    out
}

/// A one-page document whose `/Info` title, outline title and content stream
/// all carry escape sequences, with the `/Info` dictionary in the trailer.
fn escape_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 5 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>".to_owned(),
        "<< /Length 2 >>\nstream\n\u{1}\nendstream".to_owned(),
        "<< /Type /Outlines /First 6 0 R /Last 6 0 R /Count 1 >>".to_owned(),
        format!(
            "<< /Title {} /Parent 5 0 R >>",
            utf16_string("\u{1b}[2J\u{1b}[31mBookmark")
        ),
        format!(
            "<< /Title {} /Author (Author) >>",
            utf16_string("\u{1b}[2J\u{1b}[31mEvil title")
        ),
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
            "trailer\n<< /Size {} /Root 1 0 R /Info 7 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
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

/// No C0 control except the whitespace a terminal needs, no DEL, no C1.
fn assert_no_controls(text: &str) {
    for character in text.chars() {
        assert!(
            matches!(character, '\n' | '\t' | '\r')
                || !(character <= '\u{1f}' || ('\u{7f}'..='\u{9f}').contains(&character)),
            "control character {character:?} survived in {text:?}"
        );
    }
}

#[test]
fn info_neutralizes_escape_sequences_in_the_title() {
    let path = temp_file("info.pdf", &escape_pdf());
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["info", path]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert_no_controls(&text);
    assert!(
        text.contains("info title: [2J[31mEvil title"),
        "escape sequence was not neutralized: {text:?}"
    );
}

#[test]
fn json_info_keeps_escaping_instead_of_dropping() {
    let path = temp_file("info-json.pdf", &escape_pdf());
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["info", path, "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(!text.contains('\u{1b}'), "raw ESC in JSON: {text:?}");
    assert!(
        text.contains("\\u001b[2J"),
        "JSON must escape the control character: {text:?}"
    );
}

#[test]
fn outlines_neutralize_escape_sequences() {
    let path = temp_file("outlines.pdf", &escape_pdf());
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["outlines", path]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert_no_controls(&text);
    assert!(
        text.contains("[2J[31mBookmark"),
        "escape sequence was not neutralized: {text:?}"
    );
}

#[test]
fn stream_data_and_page_content_neutralize_escape_sequences() {
    let path = temp_file("stream.pdf", &escape_pdf());
    let path = path.to_str().expect("utf-8 path");
    for args in [vec!["stream-data", path, "4"], vec!["page-content", path]] {
        let output = run(&args);
        assert!(
            output.status.success(),
            "{}: {}",
            args.join(" "),
            stderr(&output)
        );
        let text = stdout(&output);
        assert_no_controls(&text);
    }
}

#[test]
fn render_report_neutralizes_escape_sequences() {
    let path = temp_file("render.pdf", &escape_pdf());
    let path = path.to_str().expect("utf-8 path");
    let mut png = PathBuf::from(&path);
    png.set_extension("png");
    let output = run(&["render", path, "--out", png.to_str().expect("utf-8 path")]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stderr(&output);
    assert_no_controls(&text);
    assert!(
        text.contains('\u{d7}'),
        "the unsupported-operator report should still be shown: {text:?}"
    );
    assert!(png.exists(), "the PNG was not written");
}

#[test]
fn check_neutralizes_escape_sequences() {
    let path = temp_file("check.pdf", &escape_pdf());
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["check", path, "--strict"]);
    for text in [stdout(&output), stderr(&output)] {
        assert_no_controls(&text);
    }
}
