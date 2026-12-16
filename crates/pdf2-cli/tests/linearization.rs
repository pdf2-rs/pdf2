use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn linear_pdf() -> Vec<u8> {
    let objects = [
        "<< /Linearized 1 /L 4096 /O 3 /E 2048 /N 2 /T 3800 /H [1024 128] >>",
        "<< /Type /Catalog /Pages 3 0 R >>",
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 100 100] >>",
    ];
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
            "trailer\n<< /Size {} /Root 2 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn linearization_reports_fields_and_absence() {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-linearization-{}.pdf", std::process::id()));
    std::fs::write(&path, linear_pdf()).expect("write fixture");
    let output = binary()
        .args(["linearization", path.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("file length: 4096"), "{text}");
    assert!(text.contains("page count: 2"), "{text}");
    assert!(text.contains("hint offset: 1024"), "{text}");

    let output = binary()
        .args(["linearization", path.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"fileLength\":4096"), "{json}");
    assert!(json.contains("\"hintOffset\":1024"), "{json}");

    let plain = fixture("page-tree.pdf");
    let output = binary()
        .args(["linearization", plain.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert!(stdout(&output).contains("\"linearization\":null"));
    let _ = std::fs::remove_file(path);
}
