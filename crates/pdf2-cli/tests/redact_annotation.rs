use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pdf2::Document;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-redact-{}-{name}", std::process::id()));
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

fn redacted() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 40] /Contents (keep) /OverlayText (Old) >>",
        "<< /Type /Annot /Subtype /Square /Rect [70 10 90 30] >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

fn refused(args: &[&str], out: &Path) {
    let _ = std::fs::remove_file(out);
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.exists(), "refused command wrote output");
}

#[test]
fn set_annotation_details_redact_round_trips_and_refuses() {
    let file = temp_file("redacted.pdf", &redacted());
    let spec = temp_file(
        "redact.json",
        br#"{"redact":{"overlayText":"Updated","defaultAppearance":"/Helv 14 Tf 0 g","quadding":2,"fillColor":[1,1,1],"repeat":true}}"#,
    );
    let out = temp_file("redact-out.pdf", b"");
    let output = run(&[
        "set-annotation-details",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--index",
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
    let items = document.redact_annotations(0).expect("redacts");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].overlay_text.as_deref(), Some("Updated"));
    assert_eq!(
        items[0].default_appearance.as_deref(),
        Some("/Helv 14 Tf 0 g")
    );
    assert_eq!(items[0].quadding, 2);
    assert_eq!(items[0].fill_color, vec![1.0, 1.0, 1.0]);
    assert_eq!(items[0].repeat, Some(true));
    assert_eq!(
        document.page_annotation_details(0).expect("details")[0]
            .contents
            .as_deref(),
        Some("keep")
    );

    let clear = temp_file("redact-clear.json", br#"{"redact":null}"#);
    let cleared = temp_file("redact-cleared.pdf", b"");
    let output = run(&[
        "set-annotation-details",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--index",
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
    let item = &document.redact_annotations(0).expect("redacts")[0];
    assert_eq!(item.overlay_text, None);
    assert_eq!(item.default_appearance, None);
    assert_eq!(item.quadding, 0);
    assert!(item.fill_color.is_empty());
    assert_eq!(item.repeat, None);

    let refused_out = temp_file("redact-refused.pdf", b"");
    let bad_quadding = temp_file("redact-bad-q.json", br#"{"redact":{"quadding":4}}"#);
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "1",
            "--spec",
            bad_quadding.to_str().expect("path"),
            "--out",
            refused_out.to_str().expect("path"),
        ],
        &refused_out,
    );
    let bad_color = temp_file(
        "redact-bad-color.json",
        br#"{"redact":{"fillColor":[2,0,0]}}"#,
    );
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "1",
            "--spec",
            bad_color.to_str().expect("path"),
            "--out",
            refused_out.to_str().expect("path"),
        ],
        &refused_out,
    );
    let empty_overlay = temp_file("redact-empty.json", br#"{"redact":{"overlayText":""}}"#);
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "1",
            "--spec",
            empty_overlay.to_str().expect("path"),
            "--out",
            refused_out.to_str().expect("path"),
        ],
        &refused_out,
    );
    let valid = temp_file("redact-valid.json", br#"{"redact":{"quadding":1}}"#);
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "2",
            "--spec",
            valid.to_str().expect("path"),
            "--out",
            refused_out.to_str().expect("path"),
        ],
        &refused_out,
    );
}
