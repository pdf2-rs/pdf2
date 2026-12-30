use std::path::PathBuf;
use std::process::Command;

use pdf2::{AnnotationBorderEffect, Document};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-border-effect-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn fixture() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /Contents (keep) >>",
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

#[test]
fn set_annotation_properties_round_trips_and_clears_border_effect() {
    let file = temp_file("input.pdf", &fixture());
    let spec = temp_file(
        "spec.json",
        br#"{"borderEffect":{"style":"C","intensity":1.25}}"#,
    );
    let out = temp_file("out.pdf", b"");
    let output = binary()
        .args([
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
        ])
        .output()
        .expect("runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_border_effects(0).expect("reads"),
        vec![Some(AnnotationBorderEffect {
            style: "C".into(),
            intensity: 1.25,
        })]
    );
    assert_eq!(
        doc.page_annotation_details(0).expect("details")[0]
            .contents
            .as_deref(),
        Some("keep"),
        "unrelated keys are preserved"
    );

    let clear = temp_file("clear.json", br#"{"borderEffect":null}"#);
    let cleared = temp_file("cleared.pdf", b"");
    let output = binary()
        .args([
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
        ])
        .output()
        .expect("runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_border_effects(0).expect("reads"),
        vec![None]
    );

    for (name, body) in [
        (
            "bad-style.json",
            br#"{"borderEffect":{"style":"D"}}"#.as_slice(),
        ),
        (
            "bad-range.json",
            br#"{"borderEffect":{"style":"C","intensity":2.5}}"#.as_slice(),
        ),
        (
            "bad-type.json",
            br#"{"borderEffect":{"style":"C","intensity":"high"}}"#.as_slice(),
        ),
        (
            "bad-key.json",
            br#"{"borderEffect":{"style":"C","extra":1}}"#.as_slice(),
        ),
    ] {
        let bad = temp_file(name, body);
        let refused = temp_file("refused.pdf", b"unchanged");
        let output = binary()
            .args([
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
            ])
            .output()
            .expect("runs");
        assert!(!output.status.success(), "{name} must be refused");
        assert_eq!(std::fs::read(&refused).expect("read"), b"unchanged");
    }
}
