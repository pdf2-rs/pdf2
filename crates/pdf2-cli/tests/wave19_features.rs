use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::Document;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave19-{}-{name}", std::process::id()));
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

fn colored_pages() -> Vec<u8> {
    let red = stream("1 0 0 rg 0 0 100 100 re f\n");
    let green = stream("0 1 0 rg 0 0 100 100 re f\n");
    let blue = stream("0 0 1 rg 0 0 100 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &red,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 6 0 R >>",
        &green,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 8 0 R >>",
        &blue,
    ])
}

fn form_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Fields [5 0 R] >>",
        "<< /T /Agree /FT /Btn >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn add_file_attachment_and_list_attachment_annotations() {
    let file = temp_file("attach.pdf", &target_pdf());
    let data = temp_file("attach-payload.txt", b"payload bytes");
    let out = temp_file("attach-out.pdf", b"");
    let output = run(&[
        "add-file-attachment",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "40",
        "40",
        "--name",
        "payload.txt",
        "--data",
        data.to_str().expect("path"),
        "--description",
        "Payload file",
        "--color",
        "0",
        "0",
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
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"name\":\"payload.txt\""), "{stdout}");
    assert!(stdout.contains("\"bytes\":13"), "{stdout}");

    let listed = run(&[
        "attachment-annotations",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--json",
    ]);
    assert!(listed.status.success());
    let stdout = String::from_utf8_lossy(&listed.stdout);
    assert!(stdout.contains("\"filename\":\"payload.txt\""), "{stdout}");
    assert!(stdout.contains("\"bytes\":13"), "{stdout}");

    let bytes = std::fs::read(&out).expect("saved");
    let document = Document::open(bytes).expect("opens");
    let files = document.file_attachment_annotations(0).expect("reads");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].data, b"payload bytes");
    assert_eq!(files[0].icon.as_deref(), Some("Paperclip"));

    let missing = run(&[
        "add-file-attachment",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "40",
        "40",
        "--name",
        "payload.txt",
        "--data",
        "/nonexistent-payload",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!missing.status.success());
}

#[test]
fn add_stamp_writes_annotation_and_refuses_bad_names() {
    let file = temp_file("stamp.pdf", &target_pdf());
    let out = temp_file("stamp-out.pdf", b"");
    let output = run(&[
        "add-stamp",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "20",
        "90",
        "50",
        "--name",
        "Approved",
        "--contents",
        "Signed off",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&out).expect("saved")).expect("opens");
    let annotations = document
        .annotations_on(&document.page(0).expect("page"))
        .expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].subtype, "Stamp");
    assert_eq!(annotations[0].contents.as_deref(), Some("Signed off"));

    let bad = run(&[
        "add-stamp",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "20",
        "90",
        "50",
        "--name",
        "",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!bad.status.success());
}

#[test]
fn rename_form_field_cli_round_trips_and_refuses_collisions() {
    let file = temp_file("rename.pdf", &form_pdf());
    let out = temp_file("rename-out.pdf", b"");
    let output = run(&[
        "rename-form-field",
        file.to_str().expect("path"),
        "Agree",
        "Accept",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"field\":\"Accept\""), "{stdout}");
    let document = Document::open(std::fs::read(&out).expect("saved")).expect("opens");
    let names: Vec<String> = pdf2::fields(&document)
        .expect("fields")
        .into_iter()
        .map(|field| field.name)
        .collect();
    assert_eq!(names, vec!["Accept"]);
    let refused = run(&[
        "rename-form-field",
        file.to_str().expect("path"),
        "Missing",
        "Other",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!refused.status.success());
}

#[test]
fn single_named_destination_commands_add_and_remove() {
    let file = temp_file("dest.pdf", &colored_pages());
    let first = temp_file("dest-first.pdf", b"");
    let output = run(&[
        "set-named-destination",
        file.to_str().expect("path"),
        "--name",
        "First",
        "--page",
        "1",
        "--out",
        first.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let second = temp_file("dest-second.pdf", b"");
    let output = run(&[
        "set-named-destination",
        first.to_str().expect("path"),
        "--name",
        "Second",
        "--page",
        "2",
        "--xyz",
        "10",
        "20",
        "1.5",
        "--out",
        second.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let document = Document::open(std::fs::read(&second).expect("saved")).expect("opens");
    let names: Vec<String> = document
        .named_destinations()
        .expect("reads")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, vec!["First", "Second"]);

    let third = temp_file("dest-third.pdf", b"");
    let output = run(&[
        "remove-named-destination",
        second.to_str().expect("path"),
        "First",
        "--out",
        third.to_str().expect("path"),
        "--json",
    ]);
    assert!(output.status.success());
    let document = Document::open(std::fs::read(&third).expect("saved")).expect("opens");
    let names: Vec<String> = document
        .named_destinations()
        .expect("reads")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, vec!["Second"]);
    let refused = run(&[
        "remove-named-destination",
        third.to_str().expect("path"),
        "Missing",
        "--out",
        third.to_str().expect("path"),
    ]);
    assert!(!refused.status.success());
}

#[test]
fn insert_duplicate_and_move_page_commands() {
    let file = temp_file("pages.pdf", &colored_pages());
    let inserted = temp_file("pages-inserted.pdf", b"");
    let output = run(&[
        "insert-page",
        file.to_str().expect("path"),
        "--page",
        "2",
        "--content",
        "0.5 0.5 0.5 rg 0 0 10 10 re f",
        "--out",
        inserted.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&inserted).expect("saved")).expect("opens");
    assert_eq!(document.page_count().expect("pages"), 4);
    let content = document
        .page_content(&document.page(1).expect("page"))
        .expect("content");
    assert!(String::from_utf8_lossy(&content).contains("0.5 0.5 0.5 rg"));

    let duplicated = temp_file("pages-duplicated.pdf", b"");
    let output = run(&[
        "duplicate-page",
        inserted.to_str().expect("path"),
        "--page",
        "3",
        "--out",
        duplicated.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let document = Document::open(std::fs::read(&duplicated).expect("saved")).expect("opens");
    assert_eq!(document.page_count().expect("pages"), 5);
    let original = document
        .page_content(&document.page(2).expect("page"))
        .expect("content");
    let copy = document
        .page_content(&document.page(3).expect("page"))
        .expect("content");
    assert_eq!(original, copy);
    assert!(String::from_utf8_lossy(&original).contains("0 1 0 rg"));

    let moved = temp_file("pages-moved.pdf", b"");
    let output = run(&[
        "move-page",
        file.to_str().expect("path"),
        "--from",
        "1",
        "--to",
        "3",
        "--out",
        moved.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let document = Document::open(std::fs::read(&moved).expect("saved")).expect("opens");
    let colors: Vec<String> = (0..3)
        .map(|index| {
            String::from_utf8_lossy(
                &document
                    .page_content(&document.page(index).expect("page"))
                    .expect("content"),
            )
            .into_owned()
        })
        .collect();
    assert!(colors[0].contains("0 1 0 rg"), "{colors:?}");
    assert!(colors[1].contains("0 0 1 rg"), "{colors:?}");
    assert!(colors[2].contains("1 0 0 rg"), "{colors:?}");
    let refused = run(&[
        "move-page",
        file.to_str().expect("path"),
        "--from",
        "0",
        "--to",
        "2",
        "--out",
        moved.to_str().expect("path"),
    ]);
    assert!(!refused.status.success());
}
