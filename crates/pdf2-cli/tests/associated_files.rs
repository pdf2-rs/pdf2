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
    path.push(format!("pdf2-af-{}-{name}", std::process::id()));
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
fn associated_files_lists_catalog_and_page_entries() {
    let file = temp_file(
        "af.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AF [4 0 R] >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AF [6 0 R] >>",
            "<< /Type /Filespec /UF (catalog.xml) /Desc (catalog data) /AFRelationship /Data /EF << /F 5 0 R >> >>",
            "<< /Length 5 >>\nstream\nhello\nendstream",
            "<< /Type /Filespec /F (page.bin) /AFRelationship /Source /EF << /F 7 0 R >> >>",
            "<< /Length 5 >>\nstream\nworld\nendstream",
        ]),
    );
    let output = binary()
        .args(["associated-files", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("catalog: catalog.xml"), "{text}");
    assert!(text.contains("page 1: page.bin"), "{text}");
    assert!(text.contains("relationship: Data"), "{text}");

    let output = binary()
        .args(["associated-files", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(json.contains("\"filename\":\"catalog.xml\""), "{json}");
    assert!(json.contains("\"page\":1"), "{json}");
    assert!(json.contains("\"stream\":\"5 0\""), "{json}");
    let _ = std::fs::remove_file(file);
}
