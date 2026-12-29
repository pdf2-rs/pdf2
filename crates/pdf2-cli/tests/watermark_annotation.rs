use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::Document;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-watermark-{}-{name}", std::process::id()));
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

fn blank_page() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    ])
}

fn watermark_page() -> Vec<u8> {
    let appearance = "0 0 1 rg 0 0 100 60 re f\n";
    let stream = format!(
        "<< /Length {} >>\nstream\n{appearance}endstream",
        appearance.len()
    );
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Watermark /Rect [10 20 110 80] /FixedPrint << /Matrix [0 1 -1 0 5 7] /H 3 /V -2 >> /AP << /N 5 0 R >> >>",
        &stream,
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn watermark_annotations_lists_fixed_print_and_appearance() {
    let file = temp_file("list.pdf", &watermark_page());
    let output = run(&[
        "watermark-annotations",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"hasAppearance\":true"), "{stdout}");
    assert!(
        stdout.contains("\"matrix\":[0, 1, -1, 0, 5, 7]"),
        "{stdout}"
    );
    assert!(stdout.contains("\"horizontal\":3"), "{stdout}");
    assert!(stdout.contains("\"vertical\":-2"), "{stdout}");
    let text = run(&[
        "watermark-annotations",
        file.to_str().expect("path"),
        "--page",
        "1",
    ]);
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("Watermark"), "{stdout}");
    assert!(stdout.contains("appearance yes"), "{stdout}");
}

#[test]
fn add_annotation_watermark_round_trips_and_refuses_missing_text() {
    let file = temp_file("add.pdf", &blank_page());
    let out = temp_file("add-out.pdf", b"");
    let output = run(&[
        "add-annotation",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "watermark",
        "--rect",
        "20",
        "30",
        "220",
        "130",
        "--contents",
        "CONFIDENTIAL",
        "--color",
        "0.9",
        "0.1",
        "0.1",
        "--opacity",
        "0.5",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"subtype\":\"Watermark\""), "{stdout}");
    let document = Document::open(std::fs::read(&out).expect("saved")).expect("opens");
    let watermarks = document.watermark_annotations(0).expect("reads");
    assert_eq!(watermarks.len(), 1);
    assert_eq!(watermarks[0].matrix, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!(watermarks[0].horizontal, 0.0);
    assert_eq!(watermarks[0].vertical, 0.0);
    assert!(watermarks[0].has_appearance);
    assert_eq!(
        document.page_annotation_opacities(0).expect("opacities"),
        vec![0.5]
    );

    let missing = run(&[
        "add-annotation",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "watermark",
        "--rect",
        "20",
        "30",
        "220",
        "130",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!missing.status.success());
    let bad = run(&[
        "add-annotation",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "watermark",
        "--rect",
        "20",
        "30",
        "220",
        "130",
        "--contents",
        "DRAFT",
        "--opacity",
        "2",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!bad.status.success());
}
