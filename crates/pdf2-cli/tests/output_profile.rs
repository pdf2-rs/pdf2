use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_path(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-output-profile-{}-{name}", std::process::id()));
    path
}

fn pdf() -> Vec<u8> {
    let objects: [&[u8]; 5] = [
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >> ] >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        b"null",
        b"<< /Length 4 >>\nstream\nabcd\nendstream",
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
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn write_temp(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).expect("write fixture");
}

#[test]
fn output_profile_writes_the_decoded_stream() {
    let input = temp_path("input.pdf");
    let out = temp_path("profile.icc");
    write_temp(&input, &pdf());
    let output = binary()
        .args([
            "output-profile",
            input.to_str().expect("path"),
            "--out",
            out.to_str().expect("out"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert_eq!(std::fs::read(&out).expect("profile"), b"abcd");
    let text = stdout(&output);
    assert!(text.contains("wrote"), "{text}");
    assert!(text.contains("4 bytes"), "{text}");

    let output = binary()
        .args([
            "output-profile",
            input.to_str().expect("path"),
            "--out",
            out.to_str().expect("out"),
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"subtype\":\"GTS_PDFA1\""), "{json}");
    assert!(json.contains("\"bytes\":4"), "{json}");
    let _ = std::fs::remove_file(input);
    let _ = std::fs::remove_file(out);
}
