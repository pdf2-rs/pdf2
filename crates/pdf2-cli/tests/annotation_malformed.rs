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
        "pdf2-cli-malformed-annot-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn pdf(objects: &[String]) -> Vec<u8> {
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
fn add_annotation_targets_the_new_annotation_after_a_skipped_malformed_entry() {
    let input = temp("input.pdf");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [10 10 20 20] >>".into(),
        // Entry 5 is a dictionary without /Subtype: annotations_on skips it,
        // but it still occupies a slot in the raw /Annots array.
        "<< /Rect [1 1 2 2] >>".into(),
    ]);
    std::fs::write(&input.0, bytes).expect("write input");
    let out = temp("out.pdf");
    let output = binary()
        .args([
            "add-annotation",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--kind",
            "highlight",
            "--rect",
            "10",
            "20",
            "100",
            "120",
            "--contents",
            "note",
            "--title",
            "Ada",
            "--subject",
            "Review",
            "--opacity",
            "0.5",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(
        details.len(),
        2,
        "one existing valid annotation plus the new one"
    );
    let added = &details[1];
    assert_eq!(added.subtype, "Highlight");
    assert_eq!(added.contents.as_deref(), Some("note"));
    assert_eq!(added.title.as_deref(), Some("Ada"));
    assert_eq!(added.subject.as_deref(), Some("Review"));
    assert!((added.opacity - 0.5).abs() < 1e-9);
}
