use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-form-default-resources-{}-{name}",
        std::process::id()
    ));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn pdf(acroform: &str) -> Vec<u8> {
    let objects = [
        String::from("<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>"),
        String::from("<< /Type /Pages /Kids [] /Count 0 >>"),
        acroform.to_owned(),
        String::from(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        ),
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

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn forms_defaults_reports_font_aliases_and_colour_spaces() {
    let file = temp_file(
        "resources.pdf",
        &pdf(
            "<< /Fields [] /DR << /Font << /Helv 4 0 R >> /ColorSpace << /CS0 /DeviceRGB >> >> >>",
        ),
    );
    let path = file.to_str().expect("path");

    let output = run(&["forms", path, "--defaults"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = stdout(&output);
    assert!(
        text.contains("font: Helv at 4 0 Type1 Helvetica WinAnsiEncoding"),
        "{text}"
    );
    assert!(text.contains("colour space: CS0"), "{text}");

    let output = run(&["forms", path, "--defaults", "--json"]);
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(json.contains("\"alias\":\"Helv\""), "{json}");
    assert!(json.contains("\"objectId\":\"4 0\""), "{json}");
    assert!(json.contains("\"subtype\":\"Type1\""), "{json}");
    assert!(json.contains("\"baseFont\":\"Helvetica\""), "{json}");
    assert!(json.contains("\"encoding\":\"WinAnsiEncoding\""), "{json}");
    assert!(json.contains("\"colorSpaces\":[\"CS0\"]"), "{json}");
}

#[test]
fn forms_defaults_refuses_malformed_dr_and_conflicting_flags() {
    let bad = temp_file("bad.pdf", &pdf("<< /Fields [] /DR 42 >>"));
    let output = run(&["forms", bad.to_str().expect("path"), "--defaults"]);
    assert_eq!(output.status.code(), Some(2));

    let good = temp_file("good.pdf", &pdf("<< /Fields [] >>"));
    let output = run(&[
        "forms",
        good.to_str().expect("path"),
        "--settings",
        "--defaults",
    ]);
    assert_eq!(output.status.code(), Some(1));
}
