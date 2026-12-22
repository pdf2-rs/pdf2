//! A repeated `/Annots` reference is resolved and checked once per PDF/A run.

use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn build_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 4 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /F 4 >>",
    ];
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let count = objects.len() + 1;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\nstartxref\n{xref}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

#[test]
fn repeated_annotation_reference_is_checked_once() {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-pdfa-annot-reuse-{}.pdf", std::process::id()));
    std::fs::write(&path, build_pdf()).expect("write fixture");
    let output = binary()
        .args([
            "check",
            path.to_str().expect("utf-8"),
            "--profile",
            "pdfa-2b",
        ])
        .output()
        .expect("spawn pdf2");
    let _ = std::fs::remove_file(&path);
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        text.matches("has no /AP appearance dictionary").count(),
        1,
        "the shared annotation object is checked once: {text}"
    );
}
