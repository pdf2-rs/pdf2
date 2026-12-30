//! A crafted PDF whose annotation `/BM` array holds more entries than the
//! 4096-entry ceiling must be reported and capped instead of cloning every
//! entry. Entries beyond the ceiling are not inspected, while a malformed
//! blend name within the ceiling keeps its existing finding.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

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
        "pdf2-cli-annotation-blend-cap-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn oversized_blend_pdf() -> Vec<u8> {
    let mut oversized = b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 \
                          /BM [ /Normal"
        .to_vec();
    for _ in 1..4096 {
        oversized.extend_from_slice(b" /Normal");
    }
    // Entry 4096 lies past the ceiling and must not be inspected.
    oversized.extend_from_slice(b" /Bogus ] >>");

    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Annots [4 0 R 5 0 R] >>"
            .to_vec(),
        oversized,
        b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 \
          /BM [ /Bogus ] >>"
            .to_vec(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn pdfa_annotation_blend_walk_stops_at_4096_entries() {
    let file = temp();
    std::fs::write(&file.0, oversized_blend_pdf()).expect("write pdf");
    let output = Command::new(env!("CARGO_BIN_EXE_pdf2"))
        .args([
            "check",
            file.0.to_str().expect("utf-8 path"),
            "--profile",
            "pdfa-2b",
        ])
        .output()
        .expect("spawn pdf2");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("page 0 annotation 0: /BM has 4097 entries; checking only the first 4096"),
        "{stdout}"
    );
    assert!(
        !stdout.contains("page 0 annotation 0: /BM is not a blend mode defined in ISO 32000"),
        "{stdout}"
    );
    assert!(
        stdout.contains("page 0 annotation 1: /BM is not a blend mode defined in ISO 32000"),
        "{stdout}"
    );
}
