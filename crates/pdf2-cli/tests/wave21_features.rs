use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{Document, FieldKind, MutableDocument};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave21-{}-{name}", std::process::id()));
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

fn plain() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn add_signature_field_command_round_trips_and_refuses_duplicates() {
    let file = temp_file("signature.pdf", &plain());
    let spec = temp_file(
        "signature.json",
        br#"{"name":"Approval","rect":[10,10,150,50],"tooltip":"Sign here","required":true}"#,
    );
    let out = temp_file("signature-out.pdf", b"");
    let output = run(&[
        "add-signature-field",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Approval");
    assert_eq!(fields[0].kind, FieldKind::Signature);
    assert_eq!(fields[0].flags, 2);

    let duplicate = temp_file("signature-dup.pdf", b"");
    let output = run(&[
        "add-signature-field",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        duplicate.to_str().expect("path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!duplicate.exists() || std::fs::metadata(&duplicate).expect("stat").len() == 0);
}

#[test]
fn set_attachment_params_command_round_trips() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("report.txt", b"hello", Some("desc"))
        .expect("attaches");
    let file = temp_file("attachment.pdf", &edit.save_incremental().expect("saves"));
    let spec = temp_file(
        "attachment.json",
        br#"{"subtype":"text/plain","size":5,"creationDate":"D:20260102030405Z","modificationDate":"D:20260203040506Z","checksum":"abcd"}"#,
    );
    let out = temp_file("attachment-out.pdf", b"");
    let output = run(&[
        "set-attachment-params",
        file.to_str().expect("path"),
        "--name",
        "report.txt",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let parameters = document
        .attachment_parameters("report.txt")
        .expect("read")
        .expect("present");
    assert_eq!(parameters.subtype.as_deref(), Some("text/plain"));
    assert_eq!(parameters.size, Some(5));
    assert_eq!(parameters.checksum.as_deref(), Some(b"abcd".as_slice()));
    assert!(parameters.creation_date.is_some());
    assert!(parameters.modification_date.is_some());
}

#[test]
fn annotation_properties_and_quad_points_commands_round_trip() {
    let annotations = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 80 40] >>",
    ]);
    let file = temp_file("annotations.pdf", &annotations);
    let spec = temp_file(
        "properties.json",
        br#"{"rotation":90,"appearance":{"rotation":270,"borderColor":[1,0,0],"backgroundColor":[0.5],"caption":"Note"},"quadPoints":[[10,40],[80,40],[10,10],[80,10]]}"#,
    );
    let out = temp_file("properties-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        document.page_annotation_rotations(0).expect("rotations"),
        vec![Some(90)]
    );
    let appearance = document
        .page_annotation_appearance_characteristics(0)
        .expect("appearance");
    let appearance = appearance[0].as_ref().expect("present");
    assert_eq!(appearance.rotation, Some(270));
    assert_eq!(
        appearance.border_color.as_deref(),
        Some([1.0, 0.0, 0.0].as_slice())
    );
    assert_eq!(
        appearance.background_color.as_deref(),
        Some([0.5].as_slice())
    );
    assert_eq!(appearance.caption.as_deref(), Some("Note"));
    assert_eq!(
        document.page_annotation_details(0).expect("details")[0].quad_points,
        vec![(10.0, 40.0), (80.0, 40.0), (10.0, 10.0), (80.0, 10.0)]
    );
}
