//! CLI action `/Next` chains: JSON output and authoring specs.

use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{Action, ActionDetail, ActionStep, Document};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-action-next-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn fresh(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-action-next-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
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

fn chain_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R] >>",
        "<< /S /URI /URI (https://open.test/) /Next 5 0 R >>",
        "<< /S /Named /N /NextPage >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://link.test/) /Next [5 0 R] >> >>",
    ])
}

fn form_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Fields [5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 50 20] /P 3 0 R >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn links_and_open_action_json_expose_next() {
    let file = temp_file("chain.pdf", &chain_pdf());
    let output = run(&["open-action", file.to_str().expect("path"), "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        json.contains(
            "\"openAction\":{\"action\":\"uri\",\"target\":\"https://open.test/\",\"next\":[{\"action\":\"named\",\"target\":\"NextPage\",\"name\":\"NextPage\"}]}"
        ),
        "{json}"
    );

    let output = run(&["links", file.to_str().expect("path"), "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        json.contains(
            "\"action\":\"uri\",\"target\":\"https://link.test/\",\"next\":[{\"action\":\"named\",\"target\":\"NextPage\",\"name\":\"NextPage\"}]"
        ),
        "{json}"
    );
}

#[test]
fn authoring_commands_accept_next_and_refuse_invalid_chains() {
    let field_file = temp_file("field.pdf", &form_pdf());
    let spec = temp_file(
        "field-chain.json",
        br#"{"action":"uri","target":"https://field.test/","next":[{"action":"named","name":"FirstPage"},{"action":"uri","target":"https://nested.test/","next":{"action":"named","name":"LastPage"}}]}"#,
    );
    let out = fresh("field-out.pdf");
    let output = run(&[
        "set-field-action",
        field_file.to_str().expect("path"),
        "Name",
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
        document.field_action_with_next("Name").expect("field"),
        Some(ActionStep {
            action: ActionDetail::Action(Action::Uri("https://field.test/".to_owned())),
            next: vec![
                ActionStep {
                    action: ActionDetail::Action(Action::Named("FirstPage".to_owned())),
                    next: Vec::new(),
                },
                ActionStep {
                    action: ActionDetail::Action(Action::Uri("https://nested.test/".to_owned())),
                    next: vec![ActionStep {
                        action: ActionDetail::Action(Action::Named("LastPage".to_owned())),
                        next: Vec::new(),
                    }],
                },
            ],
        })
    );

    let bad_spec = temp_file(
        "field-bad-chain.json",
        br#"{"action":"uri","target":"https://bad.test/","next":{"action":"other","target":"x"}}"#,
    );
    let refused = fresh("field-refused.pdf");
    let output = run(&[
        "set-field-action",
        field_file.to_str().expect("path"),
        "Name",
        "--spec",
        bad_spec.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused.exists());

    let page_file = temp_file(
        "two.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    );
    let outlines_spec = temp_file(
        "outlines-chain.json",
        br#"[{"title":"Chain","action":{"action":"uri","target":"https://outline.test/","next":{"action":"named","name":"LastPage"}}}]"#,
    );
    let outlines_out = fresh("outlines-out.pdf");
    let output = run(&[
        "set-outlines",
        page_file.to_str().expect("path"),
        "--outlines",
        outlines_spec.to_str().expect("path"),
        "--out",
        outlines_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = run(&["outlines", outlines_out.to_str().expect("path"), "--json"]);
    assert!(output.status.success());
    let json = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        json.contains(
            "\"action\":\"uri\",\"target\":\"https://outline.test/\",\"next\":[{\"action\":\"named\",\"target\":\"LastPage\",\"name\":\"LastPage\"}]"
        ),
        "{json}"
    );

    let link_spec = temp_file(
        "link-chain.json",
        br#"{"action":"uri","target":"https://added.test/","next":{"action":"named","name":"FirstPage"}}"#,
    );
    let link_out = fresh("link-out.pdf");
    let output = run(&[
        "add-link-action",
        page_file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "80",
        "30",
        "--spec",
        link_spec.to_str().expect("path"),
        "--out",
        link_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = run(&["links", link_out.to_str().expect("path"), "--json"]);
    assert!(output.status.success());
    let json = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        json.contains(
            "\"action\":\"uri\",\"target\":\"https://added.test/\",\"next\":[{\"action\":\"named\",\"target\":\"FirstPage\",\"name\":\"FirstPage\"}]"
        ),
        "{json}"
    );
}
