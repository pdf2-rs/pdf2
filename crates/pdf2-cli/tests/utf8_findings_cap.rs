//! A PDF/A file with many invalid UTF-8 names must report a bounded number of
//! findings rather than one finding per name (at most 256, matching the other
//! wave-11 value-limit walk).

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_FINDINGS: usize = 256;

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp() -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-utf8-cap-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn document_with_bad_names(count: usize) -> Vec<u8> {
    let mut array = b"[ /DeviceN [".to_vec();
    for _ in 0..count {
        array.extend_from_slice(b" /Bad#FF");
    }
    array.extend_from_slice(b" ] /DeviceGray ]");
    let objects: [&[u8]; 4] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        &array,
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn cli_reports_at_most_256_utf8_name_findings() {
    let file = temp();
    std::fs::write(&file.0, document_with_bad_names(300)).expect("write pdf");
    let output = Command::new(env!("CARGO_BIN_EXE_pdf2"))
        .args([
            "check",
            file.0.to_str().expect("utf-8 path"),
            "--profile",
            "pdfa-2b",
        ])
        .output()
        .expect("spawn pdf2");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    let count = stdout
        .lines()
        .filter(|line| line.starts_with("pdfa-utf8-names ("))
        .count();
    assert_eq!(count, MAX_FINDINGS, "{stdout}");
    assert!(
        stdout.contains(&format!("findings: {}", file.0.display())),
        "{stdout}"
    );
}
