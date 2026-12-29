//! CLI JSON exposes exact destination view forms and arguments additively.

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
    path.push(format!(
        "pdf2-destination-view-{}-{name}",
        std::process::id()
    ));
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
fn destination_outline_link_and_open_action_json_expose_view_details() {
    let file = temp_file(
        "views.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /Dests << /Start [3 0 R /FitBH null] >> \
/Outlines 4 0 R /OpenAction [3 0 R /XYZ 1 null 2] >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [6 0 R 7 0 R] >>",
            "<< /Type /Outlines /First 5 0 R >>",
            "<< /Title (Book) /Dest [3 0 R /FitBH 42] >>",
            "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << /S /GoTo /D [3 0 R /FitV 7] >> >>",
            "<< /Type /Annot /Subtype /Link /Rect [0 5 5 10] \
/A << /S /GoToR /F (other.pdf) /D [0 /FitR 1 2 3 4] >> >>",
        ]),
    );
    let path = file.to_str().expect("path");

    let output = binary()
        .args(["destinations", path, "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"kind\":\"fit-horizontal\""), "{json}");
    assert!(
        json.contains("\"view\":{\"form\":\"FitBH\",\"args\":[null]}"),
        "{json}"
    );

    let output = binary()
        .args(["outlines", path, "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains("\"destination\":{\"page\":1,\"kind\":\"fit-horizontal\",\"view\":{\"form\":\"FitBH\",\"args\":[42]}}"),
        "{json}"
    );

    let output = binary()
        .args(["links", path, "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains("\"action\":\"goto\",\"target\":1,\"page\":1,\"kind\":\"fitVertically\",\"contents\":null,\"view\":{\"form\":\"FitV\",\"args\":[7]}"),
        "{json}"
    );
    assert!(
        json.contains("\"action\":\"gotor\",\"target\":\"other.pdf\",\"file\":\"other.pdf\",\"page\":1,\"kind\":\"fitRectangle\",\"name\":null,\"newWindow\":false,\"contents\":null,\"view\":{\"form\":\"FitR\",\"args\":[1,2,3,4]}"),
        "{json}"
    );

    let output = binary()
        .args(["open-action", path, "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains("\"action\":\"goto\",\"target\":1,\"page\":1,\"kind\":\"xyz\",\"view\":{\"form\":\"XYZ\",\"args\":[1,null,2]}"),
        "{json}"
    );
    let _ = std::fs::remove_file(file);
}
