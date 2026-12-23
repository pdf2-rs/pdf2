//! A crafted PDF whose catalog `/OutputIntents` array holds more entries than
//! the library's 4096 ceiling must be capped by the PDF/A output-intent check
//! instead of resolving and reporting every entry.
//!
//! The array here has 4097 entries: index 0 is an integer (reported), indices
//! 1..=4095 reference one shared intent dictionary, and index 4096 is a
//! second integer beyond the ceiling. Before the cap the check walked all
//! 4097 entries and reported both integers; with the cap it reports index 0,
//! the truncation finding, and never resolves the entry at index 4096.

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
        "pdf2-cli-output-intents-cap-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn oversized_output_intents_pdf() -> Vec<u8> {
    let mut intents = b"[ 0".to_vec();
    for _ in 0..4095 {
        intents.extend_from_slice(b" 4 0 R");
    }
    intents.extend_from_slice(b" 0 ]");
    let mut catalog = b"<< /Type /Catalog /Pages 2 0 R /OutputIntents ".to_vec();
    catalog.extend_from_slice(&intents);
    catalog.extend_from_slice(b" >>");

    let mut profile = vec![0_u8; 40];
    profile[16..20].copy_from_slice(b"RGB ");
    profile[36..40].copy_from_slice(b"acsp");
    let mut stream = b"<< /N 3 /Length 40 >>\nstream\n".to_vec();
    stream.extend_from_slice(&profile);
    stream.extend_from_slice(b"\nendstream");

    let objects: Vec<Vec<u8>> = vec![
        catalog,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_vec(),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>".to_vec(),
        stream,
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
fn pdfa_output_intent_walk_stops_at_4096_entries() {
    let file = temp();
    std::fs::write(&file.0, oversized_output_intents_pdf()).expect("write pdf");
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
        stdout.contains("/OutputIntents has 4097 entries; checking only the first 4096"),
        "{stdout}"
    );
    assert!(
        stdout.contains("output intent 0 is not a dictionary"),
        "{stdout}"
    );
    assert!(
        !stdout.contains("output intent 4096 is not a dictionary"),
        "{stdout}"
    );
    let reported = stdout
        .lines()
        .filter(|line| line.starts_with("pdfa-output-intent ("))
        .count();
    assert_eq!(reported, 2, "{stdout}");
}
