//! Oversized CLI authoring JSON arrays are refused before conversion.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;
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
        "pdf2-cli-json-cap-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn pdf() -> Temp {
    let file = temp("input.pdf");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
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
    out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    std::fs::write(&file.0, out).expect("write pdf");
    file
}

fn array_of(entry: impl Fn(usize) -> String) -> String {
    let mut text = String::from("[");
    for index in 0..4097 {
        if index > 0 {
            text.push(',');
        }
        write!(&mut text, "{}", entry(index)).expect("format entry");
    }
    text.push(']');
    text
}

fn assert_refused(args: &[&str], out: &Temp) {
    let output = binary().args(args).output().expect("spawn pdf2");
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("too many entries"),
        "expected the CLI array cap to refuse first: {stderr}"
    );
    assert!(!out.0.exists(), "refusal wrote no output");
}

#[test]
fn oversized_named_destinations_json_is_refused_before_conversion() {
    let input = pdf();
    let json = temp("destinations.json");
    let body = array_of(|index| format!("{{\"name\":\"d{index}\",\"page\":1}}"));
    std::fs::write(&json.0, body).expect("write json");
    let out = temp("out.pdf");
    assert_refused(
        &[
            "set-named-destinations",
            input.0.to_str().expect("utf-8"),
            "--destinations",
            json.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        &out,
    );
}

#[test]
fn oversized_requirements_json_is_refused_before_conversion() {
    let input = pdf();
    let json = temp("requirements.json");
    std::fs::write(&json.0, array_of(|_| "{\"subtype\":\"Foo\"}".to_owned())).expect("write json");
    let out = temp("out.pdf");
    assert_refused(
        &[
            "set-requirements",
            input.0.to_str().expect("utf-8"),
            "--requirements",
            json.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        &out,
    );
}

#[test]
fn oversized_geospatial_number_array_is_refused_before_conversion() {
    let input = pdf();
    let json = temp("geospatial.json");
    let numbers = array_of(|_| "0".to_owned());
    let body = format!("{{\"gcs\":{{}},\"gpts\":[1,2],\"bounds\":{numbers}}}");
    std::fs::write(&json.0, body).expect("write json");
    let out = temp("out.pdf");
    assert_refused(
        &[
            "set-geospatial",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--geospatial",
            json.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        &out,
    );
}

#[test]
fn oversized_outline_json_tree_is_refused_before_conversion() {
    let input = pdf();
    let json = temp("outlines.json");
    let mut body = String::from("[");
    for index in 0..300_000 {
        if index > 0 {
            body.push(',');
        }
        body.push('0');
    }
    body.push(']');
    std::fs::write(&json.0, body).expect("write json");
    let out = temp("out.pdf");
    let output = binary()
        .args([
            "set-outlines",
            input.0.to_str().expect("utf-8"),
            "--outlines",
            json.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("too many values"),
        "expected the CLI value cap to refuse first: {stderr}"
    );
    assert!(!out.0.exists(), "refusal wrote no output");
}
