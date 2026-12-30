use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-form-top-{}-{name}", std::process::id()));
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
fn set_field_metadata_top_index_and_forms_json_round_trip() {
    let file = temp_file(
        "form.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R 4 0 R] >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /Annot /Subtype /Widget /FT /Ch /T (Choice) /Rect [0 0 100 20] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [0 0 100 20] >>",
        ]),
    );
    let out = temp_file("form-out.pdf", b"");
    let status = binary()
        .args([
            "set-field-metadata",
            file.to_str().expect("path"),
            "Choice",
            "--top-index",
            "5",
            "--out",
            out.to_str().expect("path"),
        ])
        .status()
        .expect("spawn");
    assert!(status.success());
    let document = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        document.form_choice_top_indexes().expect("indexes"),
        vec![Some(5), None]
    );
    let output = binary()
        .args(["forms", out.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"topIndex\":5"), "{text}");

    let cleared = temp_file("form-cleared.pdf", b"");
    let status = binary()
        .args([
            "set-field-metadata",
            out.to_str().expect("path"),
            "Choice",
            "--clear-top-index",
            "--out",
            cleared.to_str().expect("path"),
        ])
        .status()
        .expect("spawn");
    assert!(status.success());
    let document = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(
        document.form_choice_top_indexes().expect("indexes"),
        vec![None, None]
    );

    let bad = temp_file("form-bad.pdf", b"");
    let output = binary()
        .args([
            "set-field-metadata",
            file.to_str().expect("path"),
            "Choice",
            "--top-index",
            "-1",
            "--out",
            bad.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());

    let non_choice = temp_file("form-non-choice.pdf", b"");
    let output = binary()
        .args([
            "set-field-metadata",
            file.to_str().expect("path"),
            "Name",
            "--top-index",
            "1",
            "--out",
            non_choice.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
}
