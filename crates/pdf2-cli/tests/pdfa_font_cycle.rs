//! A crafted Type 0 font whose `/DescendantFonts` cycle back to a font
//! dictionary must end the PDF/A font walk, not overflow the stack.

use std::path::{Path, PathBuf};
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

fn temp_pdf(objects: &[&str]) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-font-cycle-{}-{}.pdf",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let content = "BT /F1 12 Tf 10 10 Td (A) Tj ET";
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    offsets.push(out.len());
    out.extend_from_slice(
        format!(
            "{} 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            objects.len() + 1,
            content.len()
        )
        .as_bytes(),
    );
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 2).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 2
        )
        .as_bytes(),
    );
    std::fs::write(&path, out).expect("write pdf");
    Temp(path)
}

fn check(path: &Path) -> Output {
    binary()
        .args([
            "check",
            path.to_str().expect("utf-8 path"),
            "--profile",
            "pdfa-2b",
        ])
        .output()
        .expect("spawn pdf2")
}

fn assert_terminates(output: &Output) {
    let code = output.status.code();
    assert!(
        matches!(code, Some(0..=2)),
        "check must finish normally, got {code:?}; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("pdfa-font") && stdout.contains("/F1"),
        "the font walk must report the unembedded composite font; stdout: {stdout}"
    );
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("stack overflow"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_self_referential_descendant_font_terminates() {
    let pdf = temp_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        "<< /Type /Font /Subtype /Type0 /BaseFont /Loop /Encoding /Identity-H \
         /DescendantFonts [4 0 R] >>",
    ]);
    assert_terminates(&check(&pdf.0));
}

#[test]
fn a_two_object_descendant_font_cycle_terminates() {
    let pdf = temp_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /Font << /F1 4 0 R >> >> /Contents 6 0 R >>",
        "<< /Type /Font /Subtype /Type0 /BaseFont /LoopA /Encoding /Identity-H \
         /DescendantFonts [5 0 R] >>",
        "<< /Type /Font /Subtype /Type0 /BaseFont /LoopB /Encoding /Identity-H \
         /DescendantFonts [4 0 R] >>",
    ]);
    assert_terminates(&check(&pdf.0));
}
