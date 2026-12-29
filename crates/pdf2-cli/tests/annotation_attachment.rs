use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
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

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp_path(suffix: &str) -> Temp {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-annotation-attachment-{}-{}-{suffix}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    Temp(path)
}

fn annotation_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 40 40] >>",
    ])
}

#[test]
fn annotation_attachment_attach_and_remove_through_the_cli() {
    let input = temp_path("in.pdf");
    std::fs::write(&input.0, annotation_pdf()).expect("write input");
    let payload = temp_path("payload.bin");
    std::fs::write(&payload.0, b"annotation payload").expect("write payload");
    let attached = temp_path("attached.pdf");
    let output = binary()
        .args([
            "attach",
            input.0.to_str().expect("path"),
            "note.bin",
            payload.0.to_str().expect("path"),
            "--page",
            "1",
            "--annotation",
            "1",
            "--description",
            "Annotation note",
            "--relationship",
            "Data",
            "--out",
            attached.0.to_str().expect("path"),
        ])
        .output()
        .expect("spawn attach");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&attached.0).expect("read attached");
    let document = pdf2::Document::open(&saved[..]).expect("reopen attached");
    let files = document
        .page_annotation_associated_files(0, 0)
        .expect("annotation associated files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].filename.as_deref(), Some("note.bin"));
    assert_eq!(files[0].description.as_deref(), Some("Annotation note"));
    assert_eq!(files[0].relationship.as_deref(), Some("Data"));
    assert_eq!(
        document.associated_file_data(&files[0]).expect("data"),
        b"annotation payload"
    );
    assert!(
        document
            .associated_files()
            .expect("catalog/page")
            .is_empty(),
        "the association is on the annotation only"
    );

    let detached = temp_path("detached.pdf");
    let output = binary()
        .args([
            "remove-annotation-attachment",
            attached.0.to_str().expect("path"),
            "--page",
            "1",
            "--annotation",
            "1",
            "--name",
            "note.bin",
            "--out",
            detached.0.to_str().expect("path"),
            "--json",
        ])
        .output()
        .expect("spawn remove");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"annotation\":1"), "{stdout}");
    assert!(stdout.contains("\"name\":\"note.bin\""), "{stdout}");
    let saved = std::fs::read(&detached.0).expect("read detached");
    let document = pdf2::Document::open(&saved[..]).expect("reopen detached");
    assert!(
        document
            .page_annotation_associated_files(0, 0)
            .expect("annotation files")
            .is_empty(),
        "the annotation /AF array is pruned"
    );
    let embedded = document.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1, "the embedded file stays");
    assert_eq!(
        document.embedded_file_data(&embedded[0]).expect("data"),
        b"annotation payload"
    );

    let refused_out = temp_path("refused.pdf");
    let output = binary()
        .args([
            "attach",
            attached.0.to_str().expect("path"),
            "note.bin",
            payload.0.to_str().expect("path"),
            "--page",
            "1",
            "--annotation",
            "1",
            "--out",
            refused_out.0.to_str().expect("path"),
        ])
        .output()
        .expect("spawn duplicate attach");
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused_out.0.exists());
    assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));

    let missing_out = temp_path("missing.pdf");
    let output = binary()
        .args([
            "attach",
            input.0.to_str().expect("path"),
            "missing.bin",
            payload.0.to_str().expect("path"),
            "--page",
            "1",
            "--annotation",
            "2",
            "--out",
            missing_out.0.to_str().expect("path"),
        ])
        .output()
        .expect("spawn missing annotation attach");
    assert_eq!(output.status.code(), Some(2));
    assert!(!missing_out.0.exists());
}
