use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::Document;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave25-{}-{name}", std::process::id()));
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
    let green = stream("0 1 0 rg 0 0 100 100 re f\n");
    let red = stream("1 0 0 rg 0 0 110 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &green,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 110 100] /Contents 6 0 R >>",
        &red,
    ])
}

fn source_pdf() -> Vec<u8> {
    let blue = stream("0 0 1 rg 10 10 40 40 re f\n");
    let yellow = stream("1 1 0 rg 20 20 30 30 re f\n");
    let magenta = stream("1 0 1 rg 0 0 50 50 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 /MediaBox [0 0 300 200] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [9 0 R] >>",
        &blue,
        "<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>",
        &yellow,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 200] /Contents 10 0 R >>",
        "<< /ProcSet [/PDF] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 10 40 40] /Contents (note) /P 3 0 R >>",
        &magenta,
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn media_width(document: &Document, index: usize) -> f64 {
    let page = document.page(index).expect("page");
    document
        .page_boxes(&page)
        .expect("boxes")
        .media_box
        .expect("media box")
        .width()
}

#[test]
fn import_page_at_inserts_before_the_named_position() {
    let target = temp_file("at-target.pdf", &target_pdf());
    let source = temp_file("at-source.pdf", &source_pdf());
    let out = temp_file("at-out.pdf", b"");
    let output = run(&[
        "import-page",
        target.to_str().expect("path"),
        "--from",
        source.to_str().expect("path"),
        "--page",
        "2",
        "--at",
        "2",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    success(&output);
    let document = Document::open_path(&out).expect("opens");
    assert_eq!(document.page_count().expect("count"), 3);
    assert_eq!(media_width(&document, 0), 100.0);
    assert_eq!(media_width(&document, 1), 300.0);
    assert_eq!(media_width(&document, 2), 110.0);
    let page = document.page(1).expect("imported");
    assert!(
        String::from_utf8_lossy(&document.page_content(&page).expect("content"))
            .contains("1 1 0 rg")
    );

    let bad_out = temp_file("at-bad.pdf", b"");
    let bad = run(&[
        "import-page",
        target.to_str().expect("path"),
        "--from",
        source.to_str().expect("path"),
        "--page",
        "1",
        "--at",
        "9",
        "--out",
        bad_out.to_str().expect("path"),
    ]);
    assert!(!bad.status.success());
    assert!(std::fs::read(&bad_out).expect("read").is_empty());
}

#[test]
fn import_pages_appends_selected_pages_and_refuses_bad_lists() {
    let target = temp_file("pages-target.pdf", &target_pdf());
    let source = temp_file("pages-source.pdf", &source_pdf());
    let out = temp_file("pages-out.pdf", b"");
    let output = run(&[
        "import-pages",
        target.to_str().expect("path"),
        "--from",
        source.to_str().expect("path"),
        "--pages",
        "1,3",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"pages\":[1,3]"), "{stdout}");
    assert!(stdout.contains("\"pageCount\":4"), "{stdout}");
    let document = Document::open_path(&out).expect("opens");
    assert_eq!(document.page_count().expect("count"), 4);
    assert_eq!(media_width(&document, 2), 300.0);
    assert_eq!(media_width(&document, 3), 320.0);

    let bad_out = temp_file("pages-bad.pdf", b"");
    for pages in ["1,1", "9", "0", "1-"] {
        let bad = run(&[
            "import-pages",
            target.to_str().expect("path"),
            "--from",
            source.to_str().expect("path"),
            "--pages",
            pages,
            "--out",
            bad_out.to_str().expect("path"),
        ]);
        assert!(!bad.status.success(), "pages `{pages}` must be refused");
        assert!(std::fs::read(&bad_out).expect("read").is_empty());
    }
}

#[test]
fn import_document_appends_every_source_page() {
    let target = temp_file("doc-target.pdf", &target_pdf());
    let source = temp_file("doc-source.pdf", &source_pdf());
    let out = temp_file("doc-out.pdf", b"");
    let output = run(&[
        "import-document",
        target.to_str().expect("path"),
        "--from",
        source.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"pageCount\":5"), "{stdout}");
    let document = Document::open_path(&out).expect("opens");
    assert_eq!(document.page_count().expect("count"), 5);
    assert_eq!(media_width(&document, 2), 300.0);
    assert_eq!(media_width(&document, 4), 320.0);
    let page = document.page(2).expect("page");
    assert_eq!(document.annotations_on(&page).expect("annots").len(), 1);
}

#[test]
fn merge_assembles_a_new_document_from_inputs() {
    let target = temp_file("merge-target.pdf", &target_pdf());
    let source = temp_file("merge-source.pdf", &source_pdf());
    let out = temp_file("merge-out.pdf", b"");
    let output = run(&[
        "merge",
        out.to_str().expect("path"),
        "--from",
        source.to_str().expect("path"),
        "--from",
        target.to_str().expect("path"),
        "--json",
    ]);
    success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"pageCount\":5"), "{stdout}");
    let document = Document::open_path(&out).expect("opens");
    assert_eq!(document.page_count().expect("count"), 5);
    assert_eq!(media_width(&document, 0), 300.0);
    assert_eq!(media_width(&document, 2), 320.0);
    assert_eq!(media_width(&document, 3), 100.0);
    assert_eq!(media_width(&document, 4), 110.0);

    let missing = run(&["merge", out.to_str().expect("path")]);
    assert_eq!(missing.status.code(), Some(1));
    let unreadable = run(&[
        "merge",
        out.to_str().expect("path"),
        "--from",
        "/nonexistent/pdf2-wave25.pdf",
    ]);
    assert_eq!(unreadable.status.code(), Some(2));
}

#[test]
fn extract_pages_writes_selected_pages_and_refuses_bad_selection() {
    let source = temp_file("extract-source.pdf", &source_pdf());
    let out = temp_file("extract-out.pdf", b"");
    let output = run(&[
        "extract-pages",
        source.to_str().expect("path"),
        "--pages",
        "3,1",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"pageCount\":2"), "{stdout}");
    let document = Document::open_path(&out).expect("opens");
    assert_eq!(document.page_count().expect("count"), 2);
    assert_eq!(media_width(&document, 0), 320.0);
    assert_eq!(media_width(&document, 1), 300.0);
    let page = document.page(1).expect("page");
    assert_eq!(document.annotations_on(&page).expect("annots").len(), 1);

    let bad_out = temp_file("extract-bad.pdf", b"");
    for pages in ["", "0", "9", "3-1"] {
        let bad = run(&[
            "extract-pages",
            source.to_str().expect("path"),
            "--pages",
            pages,
            "--out",
            bad_out.to_str().expect("path"),
        ]);
        assert!(!bad.status.success(), "pages `{pages}` must be refused");
        assert!(std::fs::read(&bad_out).expect("read").is_empty());
    }
}
