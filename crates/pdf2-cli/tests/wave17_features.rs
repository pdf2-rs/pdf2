use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{Document, OptionalContentBaseState};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave17-{}-{name}", std::process::id()));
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

fn fixture() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /OCG /Name (Existing) >>",
        "<< /OCGs [5 0 R] /D << /BaseState /ON /ON [5 0 R] >> >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn document_organization_command_edits_parts_threads_groups_and_configs() {
    let file = temp_file("doc.pdf", &fixture());
    let first = temp_file(
        "first.json",
        br#"{
            "documentParts": [{"children":[{"children":[]},{}]}],
            "threads": [{"title":"Story","author":"Writer","beads":[{"page":1,"rect":[10,10,100,100]},{"page":2,"rect":[20,20,80,80]}]}],
            "optionalContentGroups": {"add":[{"name":"Layer A","intent":["Design"],"visible":false}]}
        }"#,
    );
    let out = temp_file("out1.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        file.to_str().expect("path"),
        "--spec",
        first.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(doc.document_parts().expect("parts").len(), 4);
    let threads = doc.article_threads().expect("threads");
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].title.as_deref(), Some("Story"));
    assert_eq!(threads[0].beads.len(), 2);
    let groups = doc.optional_content_groups().expect("groups");
    assert_eq!(groups.len(), 2);
    let added = groups[1].id;
    assert_eq!(added.generation, 0);
    assert_eq!(groups[1].name.as_deref(), Some("Layer A"));
    assert!(!groups[1].visible_by_default);

    let second = temp_file(
        "second.json",
        format!(
            r#"{{"optionalContentGroups":{{"update":[{{"id":"{} {}","name":"Layer A2","intent":["View"],"visible":true}}]}},"optionalContentConfigurations":{{"configurations":[{{"name":"Light","baseState":"ON","on":["5 0"],"off":["{} {}"]}},{{"name":"Dark","baseState":"OFF","on":["{} {}"],"off":["5 0"]}}],"selected":"Light"}}}}"#,
            added.number, added.generation, added.number, added.generation, added.number, added.generation
        )
        .as_bytes(),
    );
    let out2 = temp_file("out2.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        out.to_str().expect("path"),
        "--spec",
        second.to_str().expect("path"),
        "--out",
        out2.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out2).expect("read")).expect("opens");
    let configs = doc
        .optional_content_configurations()
        .expect("configurations");
    assert_eq!(configs.len(), 2);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].base_state, OptionalContentBaseState::On);
    assert_eq!(configs[1].base_state, OptionalContentBaseState::Off);
    assert_eq!(
        doc.optional_content_selected_configuration()
            .expect("selected"),
        Some("Light".into())
    );
    let groups = doc.optional_content_groups().expect("groups");
    assert_eq!(groups[1].name.as_deref(), Some("Layer A2"));
    assert!(!groups[1].visible_by_default);

    let clear = temp_file(
        "clear.json",
        br#"{"documentParts":null,"threads":null,"optionalContentConfigurations":null}"#,
    );
    let out3 = temp_file("out3.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        out2.to_str().expect("path"),
        "--spec",
        clear.to_str().expect("path"),
        "--out",
        out3.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out3).expect("read")).expect("opens");
    assert!(doc.document_parts().expect("parts").is_empty());
    assert!(doc.article_threads().expect("threads").is_empty());
    assert!(
        doc.optional_content_configurations()
            .expect("configs")
            .is_empty()
    );
}

#[test]
fn document_organization_command_refuses_bad_specs_without_output() {
    let file = temp_file("bad-doc.pdf", &fixture());
    let bad = temp_file(
        "bad.json",
        br#"{"optionalContentGroups":{"add":[{"name":""}]}}"#,
    );
    let out = temp_file("bad-out.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        file.to_str().expect("path"),
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!out.exists() || std::fs::read(&out).expect("read").is_empty());

    let unknown = temp_file("unknown.json", br#"{"bogus":1}"#);
    let output = run(&[
        "edit-document-organization",
        file.to_str().expect("path"),
        "--spec",
        unknown.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
}
