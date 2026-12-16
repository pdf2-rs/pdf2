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
    path.push(format!("pdf2-fragment-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Dests << /chapter [3 0 R /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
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
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn fragment_resolves_named_and_page_destinations() {
    let file = temp_file("fragment.pdf", &pdf());
    let path = file.to_str().expect("path");
    let output = binary()
        .args(["fragment", path, "#chapter"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert!(
        stdout(&output).contains("page 1 (fit)"),
        "{}",
        stdout(&output)
    );

    let output = binary()
        .args(["fragment", path, "#page=1", "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"destination\":{\"page\":1"), "{json}");
    assert!(json.contains("\"kind\":\"unknown\""), "{json}");

    let output = binary()
        .args(["fragment", path, "#missing"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert!(stdout(&output).contains("none"), "{}", stdout(&output));
    let _ = std::fs::remove_file(file);
}
