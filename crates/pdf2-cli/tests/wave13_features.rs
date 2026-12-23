use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{Document, FieldKind, FieldValue};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave13-{}-{name}", std::process::id()));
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

fn open_fields(path: &PathBuf) -> Vec<pdf2::Field> {
    let doc = Document::open(std::fs::read(path).expect("read")).expect("opens");
    pdf2::fields(&doc).expect("fields")
}

#[test]
fn form_field_creation_commands_chain_and_remove() {
    let file = temp_file("plain.pdf", &plain());
    let text_spec = temp_file(
        "text.json",
        br#"{"name":"Name","rect":[10,10,110,30],"value":"Hello","tooltip":"Your name","multiline":true,"maxLength":20}"#,
    );
    let first = temp_file("first.pdf", b"");
    let output = run(&[
        "add-text-field",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--spec",
        text_spec.to_str().expect("path"),
        "--out",
        first.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let fields = open_fields(&first);
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Name");
    assert_eq!(fields[0].kind, FieldKind::Text);
    assert_eq!(fields[0].value, Some(FieldValue::Text("Hello".into())));
    assert!(fields[0].is_multiline());

    let checkbox_spec = temp_file(
        "checkbox.json",
        br#"{"name":"Agree","rect":[120,10,140,30],"exportValue":"Yes","checked":true}"#,
    );
    let second = temp_file("second.pdf", b"");
    let output = run(&[
        "add-checkbox-field",
        first.to_str().expect("path"),
        "--page",
        "1",
        "--spec",
        checkbox_spec.to_str().expect("path"),
        "--out",
        second.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let choice_spec = temp_file(
        "choice.json",
        br#"{"name":"Pick","rect":[10,70,110,90],"options":["A",{"export":"b","display":"Beta"}],"selected":["b"],"combo":true}"#,
    );
    let third = temp_file("third.pdf", b"");
    let output = run(&[
        "add-choice-field",
        second.to_str().expect("path"),
        "--page",
        "1",
        "--spec",
        choice_spec.to_str().expect("path"),
        "--out",
        third.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let radio_spec = temp_file(
        "radio.json",
        br#"{"name":"Color","options":[{"rect":[10,40,30,60],"exportValue":"Red"},{"rect":[35,40,55,60],"exportValue":"Blue"}],"selected":"Blue"}"#,
    );
    let fourth = temp_file("fourth.pdf", b"");
    let output = run(&[
        "add-radio-group",
        third.to_str().expect("path"),
        "--page",
        "1",
        "--spec",
        radio_spec.to_str().expect("path"),
        "--out",
        fourth.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let fields = open_fields(&fourth);
    let names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(names, vec!["Name", "Agree", "Pick", "Color"]);
    assert_eq!(
        fields
            .iter()
            .find(|field| field.name == "Pick")
            .and_then(|field| field.value.clone()),
        Some(FieldValue::Text("b".into()))
    );
    assert_eq!(
        fields
            .iter()
            .find(|field| field.name == "Color")
            .map(|field| field.widgets.len()),
        Some(2)
    );

    let fifth = temp_file("fifth.pdf", b"");
    let output = run(&[
        "remove-form-field",
        fourth.to_str().expect("path"),
        "Pick",
        "--out",
        fifth.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let fields = open_fields(&fifth);
    let names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(names, vec!["Name", "Agree", "Color"]);

    // Invalid specs and unknown fields fail without writing an output file.
    let bad_spec = temp_file("bad.json", br#"{"name":"A.B","rect":[0,0,10,10]}"#);
    let refused = temp_file("refused.pdf", b"");
    let output = run(&[
        "add-text-field",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--spec",
        bad_spec.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused.exists() || std::fs::read(&refused).expect("read").is_empty());
    let output = run(&[
        "remove-form-field",
        file.to_str().expect("path"),
        "Missing",
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
}
