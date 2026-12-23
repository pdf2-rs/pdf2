use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::Document;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave18-{}-{name}", std::process::id()));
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

fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

fn target_pdf() -> Vec<u8> {
    let content = stream("0 1 0 rg 0 0 100 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &content,
    ])
}

fn source_pdf() -> Vec<u8> {
    let content = stream("0 0 1 rg 10 10 40 40 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 200] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>",
        &content,
        "<< /Type /Annot /Subtype /Text /Rect [10 10 40 40] /Contents (note) >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn add_path_annotation_writes_geometry() {
    let file = temp_file("path.pdf", &target_pdf());
    let out = temp_file("path-out.pdf", b"");
    let output = run(&[
        "add-path-annotation",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "polygon",
        "--points",
        "20,20 80,20 80,80 20,80",
        "--color",
        "0",
        "0",
        "1",
        "--interior-color",
        "1",
        "0",
        "0",
        "--width",
        "2",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open_path(&out).expect("opens");
    let geometry = document.annotation_geometry(0).expect("geometry");
    assert_eq!(geometry.len(), 1);
    assert_eq!(geometry[0].subtype, "Polygon");
    assert_eq!(
        geometry[0].vertices,
        vec![(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)]
    );

    let ink_out = temp_file("ink-out.pdf", b"");
    let output = run(&[
        "add-path-annotation",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "ink",
        "--points",
        "10,10 40,40; 50,50 70,30",
        "--out",
        ink_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open_path(&ink_out).expect("opens");
    let geometry = document.annotation_geometry(0).expect("geometry");
    assert_eq!(geometry[0].subtype, "Ink");
    assert_eq!(geometry[0].ink_paths.len(), 2);

    let bad = run(&[
        "add-path-annotation",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "polygon",
        "--points",
        "1,1 2,2",
        "--out",
        ink_out.to_str().expect("path"),
    ]);
    assert!(!bad.status.success());
}

#[test]
fn import_page_appends_source_page_objects() {
    let target = temp_file("import-target.pdf", &target_pdf());
    let source = temp_file("import-source.pdf", &source_pdf());
    let out = temp_file("import-out.pdf", b"");
    let output = run(&[
        "import-page",
        target.to_str().expect("path"),
        "--from",
        source.to_str().expect("path"),
        "--page",
        "1",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open_path(&out).expect("opens");
    assert_eq!(document.page_count().expect("count"), 2);
    let page = document.page(1).expect("page");
    assert!(
        String::from_utf8_lossy(&document.page_content(&page).expect("content"))
            .contains("0 0 1 rg")
    );
    let annotations = document.annotations_on(&page).expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].subtype, "Text");

    let missing = run(&[
        "import-page",
        target.to_str().expect("path"),
        "--from",
        source.to_str().expect("path"),
        "--page",
        "4",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!missing.status.success());
}

#[test]
fn catalog_version_command_sets_clears_and_refuses() {
    let file = temp_file("version.pdf", &target_pdf());
    let out = temp_file("version-out.pdf", b"");
    let output = run(&[
        "set-catalog-version",
        file.to_str().expect("path"),
        "1.7",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open_path(&out).expect("opens");
    assert_eq!(
        document.document_catalog_version().expect("read"),
        Some("1.7".to_owned())
    );
    let cleared = temp_file("version-cleared.pdf", b"");
    let output = run(&[
        "clear-catalog-version",
        out.to_str().expect("path"),
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let document = Document::open_path(&cleared).expect("opens");
    assert_eq!(document.document_catalog_version().expect("read"), None);
    let invalid = run(&[
        "set-catalog-version",
        file.to_str().expect("path"),
        "3.0",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!invalid.status.success());
}
