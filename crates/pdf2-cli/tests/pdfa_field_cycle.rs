//! A self-referential AcroForm field tree must not expand exponentially in the
//! PDF/A action/annotation walk.

use std::path::PathBuf;
use std::process::Command;

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn build_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Fields [5 0 R] >>",
        "<< /T (x) /A << /S /Launch >> /Kids [5 0 R 5 0 R] >>",
    ];
    let mut out = b"%PDF-2.0\n%\xE2\xE3\xCF\xD3\n".to_vec();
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
fn cyclic_acroform_kids_terminates_and_reports_once() {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-pdfa-field-cycle-{}.pdf", std::process::id()));
    std::fs::write(&path, build_pdf()).expect("write fixture");
    let _guard = Temp(path.clone());
    let output = Command::new(env!("CARGO_BIN_EXE_pdf2"))
        .args([
            "check",
            path.to_str().expect("utf-8"),
            "--profile",
            "pdfa-2b",
        ])
        .output()
        .expect("spawn pdf2");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert_eq!(
        text.matches("action type /Launch").count(),
        1,
        "the shared field is visited once and its forbidden action reported once: {text}"
    );
    assert_eq!(text.matches("AcroForm field contains").count(), 1, "{text}");
}
