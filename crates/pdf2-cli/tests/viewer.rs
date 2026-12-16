use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-viewer-{}-{name}", std::process::id()));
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

#[test]
fn viewer_prints_preferences_and_absence() {
    let file = temp_file(
        "viewer.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideToolbar true /FitWindow true /Direction /R /PrintScaling /None /NonFullScreenPageMode /UseOutlines /Duplex /DuplexFlipLongEdge /DisplayDocTitle 1 >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ]),
    );
    let output = binary()
        .args(["viewer", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("hide toolbar: yes"), "{text}");
    assert!(text.contains("direction right to left: yes"), "{text}");
    assert!(text.contains("duplex: DuplexFlipLongEdge"), "{text}");

    let output = binary()
        .args(["viewer", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(json.contains("\"hideToolbar\":true"), "{json}");
    assert!(
        json.contains("\"nonFullScreenPageMode\":\"UseOutlines\""),
        "{json}"
    );

    let file = temp_file(
        "absent.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ]),
    );
    let output = binary()
        .args(["viewer", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(stdout(&output).contains("none"));
}
